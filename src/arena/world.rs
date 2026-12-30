//! Monde, agents et tour E.2.

use std::num::NonZeroU16;

use thiserror::Error;

use crate::fault::Fault;
use crate::pbc::Program;
use crate::vm::{Action, Machine, MEM_SIZE};

/// Nombre maximal d'agents d'une arène : E.3 et E.4 parlent de « l'autre agent ».
pub const MAX_AGENTS: usize = 2;
/// Nombre maximal de cellules d'une grille (limite d'implémentation, design libre).
pub const MAX_GRID_CELLS: usize = 65_536;
/// Graine par défaut du générateur déterministe de `RAND`.
pub const DEFAULT_SEED: u64 = 0x5EED_1234_5678_9ABC;

/// Configuration d'une arène (design libre, README §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArenaConfig {
    /// Index maximal en x (`0..=x_max`), `7` par défaut (grille 8 × 8).
    pub x_max: u16,
    /// Index maximal en y (`0..=y_max`), `7` par défaut.
    pub y_max: u16,
    /// Dernier tour joué (E.5), `500` par défaut.
    pub turns_max: u32,
    /// Énergie gagnée par charge mangée (E.4), `10` par défaut.
    pub eat_rate: i64,
    /// Budget de gaz de chaque tour (B.1), `1000` par défaut.
    pub gas_budget: NonZeroU16,
    /// Énergie initiale du match de démonstration.
    pub initial_energy: i64,
    /// Graine du générateur déterministe de `RAND`.
    pub seed: u64,
}

impl Default for ArenaConfig {
    fn default() -> Self {
        Self {
            x_max: 7,
            y_max: 7,
            turns_max: 500,
            eat_rate: 10,
            gas_budget: NonZeroU16::new(1000).unwrap_or(NonZeroU16::MIN),
            initial_energy: 50,
            seed: DEFAULT_SEED,
        }
    }
}

/// Pourquoi une configuration ou une case de l'arène a été refusée.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ArenaError {
    /// La grille demandée dépasse [`MAX_GRID_CELLS`].
    #[error("grille trop grande : {x_max} × {y_max}")]
    GridTooLarge {
        /// Index maximal demandé en x.
        x_max: u16,
        /// Index maximal demandé en y.
        y_max: u16,
    },
    /// `turns_max` doit valoir au moins `1`.
    #[error("turns_max doit être au moins 1")]
    InvalidTurnsMax,
    /// `eat_rate` doit être positif ou nul.
    #[error("eat_rate doit être positif ou nul")]
    InvalidEatRate,
    /// L'énergie initiale doit être strictement positive.
    #[error("l'énergie initiale doit être strictement positive")]
    InvalidEnergy,
    /// Case hors de la grille.
    #[error("case hors de la grille : ({x}, {y})")]
    OutOfBounds {
        /// Abscisse refusée.
        x: u16,
        /// Ordonnée refusée.
        y: u16,
    },
    /// Case murée.
    #[error("case murée : ({x}, {y})")]
    CellBlocked {
        /// Abscisse refusée.
        x: u16,
        /// Ordonnée refusée.
        y: u16,
    },
    /// Case déjà occupée par un agent vivant.
    #[error("case occupée : ({x}, {y})")]
    Occupied {
        /// Abscisse refusée.
        x: u16,
        /// Ordonnée refusée.
        y: u16,
    },
    /// L'arène a déjà ses deux agents.
    #[error("nombre maximal d'agents atteint (deux agents)")]
    TooManyAgents,
    /// Quantité de ressource négative refusée.
    #[error("quantité de ressource négative : {amount}")]
    NegativeResource {
        /// Quantité refusée.
        amount: i64,
    },
    /// Programme de démonstration impossible à construire.
    #[error("programme de démonstration invalide")]
    InvalidProgram,
}

/// Générateur pseudo-aléatoire déterministe (xorshift64*), sans dépendance externe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rng {
    state: u64,
}

impl Rng {
    pub(crate) const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub(crate) fn next_i64(&mut self) -> i64 {
        self.next_u64() as i64
    }
}

/// Un agent de l'arène.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agent {
    /// Identifiant, attribué dans l'ordre d'ajout (`0`, puis `1`).
    pub id: u8,
    /// Abscisse courante (`0..=x_max`).
    pub x: u16,
    /// Ordonnée courante (`0..=y_max`).
    pub y: u16,
    /// Énergie courante (E.2).
    pub energy: i64,
    /// Ressources portées (E.4).
    pub carried: i64,
    /// Vrai tant que l'agent n'est pas mort (E.2, étape 6).
    pub alive: bool,
    /// Index du programme dans l'arène.
    pub(crate) program: usize,
}

/// Instantané d'un agent et de sa mémoire avant son tour (E.2, étape 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AgentSnapshot {
    pub(crate) x: u16,
    pub(crate) y: u16,
    pub(crate) energy: i64,
    pub(crate) carried: i64,
    pub(crate) alive: bool,
    pub(crate) memory: [i64; MEM_SIZE],
}

impl Default for AgentSnapshot {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            energy: 0,
            carried: 0,
            alive: false,
            memory: [0; MEM_SIZE],
        }
    }
}

/// Ce qu'un agent a produit pendant son dernier tour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentReport {
    /// Identifiant de l'agent.
    pub agent: u8,
    /// Faute normative du tour, ou `None`.
    pub fault: Option<Fault>,
    /// Gaz consommé pendant le tour.
    pub gas_used: u16,
    /// Action tentée, même échouée et même suivie d'une faute.
    pub action: Option<Action>,
}

/// Bilan d'un tour joué par [`Arena::play_turn`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnSummary {
    /// Numéro du tour joué (à partir de `1`).
    pub turn: u32,
    /// Vrai si la partie est terminée après ce tour (E.5).
    pub finished: bool,
    /// Vainqueur selon E.5 si la partie est terminée, sinon `None`.
    pub winner: Option<u8>,
}

/// Le monde mutable d'une arène.
#[derive(Debug)]
pub(crate) struct World {
    pub(crate) x_max: u16,
    pub(crate) y_max: u16,
    pub(crate) walls: Vec<bool>,
    pub(crate) resources: Vec<i64>,
    pub(crate) agents: Vec<Agent>,
    pub(crate) turn: u32,
    pub(crate) turns_max: u32,
    pub(crate) eat_rate: i64,
    pub(crate) gas_budget: NonZeroU16,
    pub(crate) rng: Rng,
    pub(crate) agent_snapshot: AgentSnapshot,
    pub(crate) resources_snapshot: Vec<i64>,
    pub(crate) reports: Vec<AgentReport>,
}

impl World {
    /// Index de la cellule `(x, y)`, ou `None` hors de la grille.
    pub(crate) fn cell_index(&self, x: u16, y: u16) -> Option<usize> {
        if x > self.x_max || y > self.y_max {
            return None;
        }
        let width = usize::from(self.x_max) + 1;
        Some(usize::from(y) * width + usize::from(x))
    }

    /// Vrai si la case est murée ; `None` hors de la grille.
    pub(crate) fn wall_at(&self, x: u16, y: u16) -> Option<bool> {
        let cell = self.cell_index(x, y)?;
        self.walls.get(cell).copied()
    }

    /// Ressource présente sur la case ; `None` hors de la grille.
    pub(crate) fn resource_at(&self, x: u16, y: u16) -> Option<i64> {
        let cell = self.cell_index(x, y)?;
        self.resources.get(cell).copied()
    }

    /// Index du premier agent vivant sur la case, s'il y en a un.
    pub(crate) fn agent_at(&self, x: u16, y: u16) -> Option<usize> {
        self.agents
            .iter()
            .position(|agent| agent.alive && agent.x == x && agent.y == y)
    }

    /// Prend l'instantané de l'agent courant et de la grille de ressources (E.2, étape 1).
    pub(crate) fn take_snapshot(&mut self, agent_index: usize, memory: [i64; MEM_SIZE]) {
        if let Some(agent) = self.agents.get(agent_index) {
            self.agent_snapshot = AgentSnapshot {
                x: agent.x,
                y: agent.y,
                energy: agent.energy,
                carried: agent.carried,
                alive: agent.alive,
                memory,
            };
        }
        for (dest, source) in self
            .resources_snapshot
            .iter_mut()
            .zip(self.resources.iter())
        {
            *dest = *source;
        }
    }

    /// Restaure l'agent courant et la grille de ressources depuis l'instantané (E.2, étape 4).
    pub(crate) fn restore(&mut self, agent_index: usize) {
        let snapshot = self.agent_snapshot;
        if let Some(agent) = self.agents.get_mut(agent_index) {
            agent.x = snapshot.x;
            agent.y = snapshot.y;
            agent.energy = snapshot.energy;
            agent.carried = snapshot.carried;
            agent.alive = snapshot.alive;
        }
        for (dest, source) in self
            .resources
            .iter_mut()
            .zip(self.resources_snapshot.iter())
        {
            *dest = *source;
        }
    }

    /// Décrémente l'énergie du tour et applique la mort (E.2, étapes 5 et 6).
    pub(crate) fn finish_agent_turn(&mut self, agent_index: usize) {
        let position = match self.agents.get(agent_index) {
            Some(agent) if agent.alive => (agent.x, agent.y),
            _ => return,
        };
        let dropped = {
            let agent = match self.agents.get_mut(agent_index) {
                Some(agent) => agent,
                None => return,
            };
            agent.energy = agent.energy.wrapping_sub(1);
            if agent.energy <= 0 {
                agent.alive = false;
                let dropped = agent.carried;
                agent.carried = 0;
                dropped
            } else {
                0
            }
        };
        if dropped > 0 {
            if let Some(cell) = self.cell_index(position.0, position.1) {
                if let Some(resource) = self.resources.get_mut(cell) {
                    *resource = resource.wrapping_add(dropped);
                }
            }
        }
    }

    pub(crate) fn alive_count(&self) -> usize {
        self.agents.iter().filter(|agent| agent.alive).count()
    }

    /// Vainqueur selon E.5 sur l'état courant : `carried`, puis `energy`, sinon match nul.
    pub(crate) fn leader(&self) -> Option<u8> {
        let mut best: Option<(u8, i64, i64)> = None;
        let mut tie = false;
        for agent in &self.agents {
            match best {
                None => {
                    best = Some((agent.id, agent.carried, agent.energy));
                    tie = false;
                }
                Some((_, carried, energy)) => {
                    if agent.carried > carried
                        || (agent.carried == carried && agent.energy > energy)
                    {
                        best = Some((agent.id, agent.carried, agent.energy));
                        tie = false;
                    } else if agent.carried == carried && agent.energy == energy {
                        tie = true;
                    }
                }
            }
        }
        if tie {
            None
        } else {
            best.map(|(id, _, _)| id)
        }
    }
}

use super::env::WorldEnv;

/// L'arène locale : le monde, les programmes et une `Machine` par agent.
#[derive(Debug)]
pub struct Arena {
    pub(crate) world: World,
    pub(crate) programs: Vec<Program>,
    pub(crate) machines: Vec<Machine>,
}

impl Arena {
    /// Construit une arène vide à partir de sa configuration.
    pub fn new(config: ArenaConfig) -> Result<Self, ArenaError> {
        if config.turns_max == 0 {
            return Err(ArenaError::InvalidTurnsMax);
        }
        if config.eat_rate < 0 {
            return Err(ArenaError::InvalidEatRate);
        }
        let width = usize::from(config.x_max) + 1;
        let height = usize::from(config.y_max) + 1;
        let cells = width.checked_mul(height).ok_or(ArenaError::GridTooLarge {
            x_max: config.x_max,
            y_max: config.y_max,
        })?;
        if cells > MAX_GRID_CELLS {
            return Err(ArenaError::GridTooLarge {
                x_max: config.x_max,
                y_max: config.y_max,
            });
        }
        let world = World {
            x_max: config.x_max,
            y_max: config.y_max,
            walls: vec![false; cells],
            resources: vec![0; cells],
            agents: Vec::with_capacity(MAX_AGENTS),
            turn: 0,
            turns_max: config.turns_max,
            eat_rate: config.eat_rate,
            gas_budget: config.gas_budget,
            rng: Rng::new(config.seed),
            agent_snapshot: AgentSnapshot::default(),
            resources_snapshot: vec![0; cells],
            reports: Vec::with_capacity(MAX_AGENTS),
        };
        Ok(Self {
            world,
            programs: Vec::with_capacity(MAX_AGENTS),
            machines: Vec::with_capacity(MAX_AGENTS),
        })
    }

    /// Ajoute un agent vivant sur une case libre et rend son identifiant.
    pub fn add_agent(
        &mut self,
        program: Program,
        x: u16,
        y: u16,
        energy: i64,
    ) -> Result<u8, ArenaError> {
        if self.world.agents.len() >= MAX_AGENTS {
            return Err(ArenaError::TooManyAgents);
        }
        if energy <= 0 {
            return Err(ArenaError::InvalidEnergy);
        }
        let cell = self
            .world
            .cell_index(x, y)
            .ok_or(ArenaError::OutOfBounds { x, y })?;
        if self.world.walls.get(cell).copied().unwrap_or(false) {
            return Err(ArenaError::CellBlocked { x, y });
        }
        if self.world.agent_at(x, y).is_some() {
            return Err(ArenaError::Occupied { x, y });
        }
        let id = u8::try_from(self.world.agents.len()).map_err(|_| ArenaError::TooManyAgents)?;
        let program_index = self.programs.len();
        self.programs.push(program);
        self.world.agents.push(Agent {
            id,
            x,
            y,
            energy,
            carried: 0,
            alive: true,
            program: program_index,
        });
        self.machines.push(Machine::new([0; MEM_SIZE]));
        Ok(id)
    }

    /// Pose un mur sur une case libre (une ressource qui y était est retirée).
    pub fn set_wall(&mut self, x: u16, y: u16) -> Result<(), ArenaError> {
        let cell = self
            .world
            .cell_index(x, y)
            .ok_or(ArenaError::OutOfBounds { x, y })?;
        if self.world.agent_at(x, y).is_some() {
            return Err(ArenaError::Occupied { x, y });
        }
        if let Some(wall) = self.world.walls.get_mut(cell) {
            *wall = true;
        }
        if let Some(resource) = self.world.resources.get_mut(cell) {
            *resource = 0;
        }
        Ok(())
    }

    /// Pose une quantité de ressource sur une case non murée.
    pub fn set_resource(&mut self, x: u16, y: u16, amount: i64) -> Result<(), ArenaError> {
        if amount < 0 {
            return Err(ArenaError::NegativeResource { amount });
        }
        let cell = self
            .world
            .cell_index(x, y)
            .ok_or(ArenaError::OutOfBounds { x, y })?;
        if self.world.walls.get(cell).copied().unwrap_or(false) {
            return Err(ArenaError::CellBlocked { x, y });
        }
        if let Some(resource) = self.world.resources.get_mut(cell) {
            *resource = amount;
        }
        Ok(())
    }

    /// Joue un tour complet : tous les agents vivants, par identifiant croissant (E.2).
    pub fn play_turn(&mut self) -> TurnSummary {
        if self.is_finished() {
            return TurnSummary {
                turn: self.world.turn,
                finished: true,
                winner: self.winner(),
            };
        }
        self.world.turn = self.world.turn.saturating_add(1);
        self.world.reports.clear();
        for index in 0..self.world.agents.len() {
            self.play_agent_turn(index);
        }
        let finished = self.world.turn >= self.world.turns_max || self.world.alive_count() <= 1;
        let winner = if finished { self.winner() } else { None };
        TurnSummary {
            turn: self.world.turn,
            finished,
            winner,
        }
    }

    fn play_agent_turn(&mut self, index: usize) {
        let (alive, program_index, id) = match self.world.agents.get(index) {
            Some(agent) => (agent.alive, agent.program, agent.id),
            None => return,
        };
        if !alive {
            return;
        }
        let memory = match self.machines.get(index) {
            Some(machine) => machine.state().memory,
            None => return,
        };
        self.world.take_snapshot(index, memory);
        let program = match self.programs.get(program_index) {
            Some(program) => program,
            None => return,
        };
        let budget = self.world.gas_budget;
        let outcome = {
            let machine = match self.machines.get_mut(index) {
                Some(machine) => machine,
                None => return,
            };
            let mut env = WorldEnv::new(&mut self.world, index);
            let result = match machine.run(program, budget, &mut env) {
                Ok(turn) => turn,
                Err(never) => match never {},
            };
            (result.fault, result.gas_used, result.action)
        };
        let fault = outcome.0;
        if fault.is_some() {
            self.world.restore(index);
            let memory = self.world.agent_snapshot.memory;
            if let Some(machine) = self.machines.get_mut(index) {
                machine.set_memory(memory);
            }
        }
        self.world.finish_agent_turn(index);
        self.world.reports.push(AgentReport {
            agent: id,
            fault,
            gas_used: outcome.1,
            action: outcome.2,
        });
    }

    /// Vrai si la partie est terminée (E.5).
    pub fn is_finished(&self) -> bool {
        self.world.turn >= self.world.turns_max || self.world.alive_count() <= 1
    }

    /// Vainqueur selon E.5 sur l'état courant, ou `None` en cas de match nul.
    pub fn winner(&self) -> Option<u8> {
        self.world.leader()
    }

    /// Les agents, dans l'ordre des identifiants.
    pub fn agents(&self) -> &[Agent] {
        &self.world.agents
    }

    /// L'agent d'identifiant `id`, s'il existe.
    pub fn agent(&self, id: u8) -> Option<&Agent> {
        self.world.agents.get(usize::from(id))
    }

    /// La mémoire persistante de l'agent d'identifiant `id`.
    pub fn memory(&self, id: u8) -> Option<&[i64; MEM_SIZE]> {
        self.machines
            .get(usize::from(id))
            .map(|machine| &machine.state().memory)
    }

    /// Le compte rendu du dernier tour joué, un par agent vivant.
    pub fn last_reports(&self) -> &[AgentReport] {
        &self.world.reports
    }

    /// Index maximal en x (`0..=x_max`).
    pub fn x_max(&self) -> u16 {
        self.world.x_max
    }

    /// Index maximal en y (`0..=y_max`).
    pub fn y_max(&self) -> u16 {
        self.world.y_max
    }

    /// Numéro du dernier tour joué (`0` avant le premier tour).
    pub fn turn(&self) -> u32 {
        self.world.turn
    }

    /// Nombre total de tours de la partie (E.5).
    pub fn turns_max(&self) -> u32 {
        self.world.turns_max
    }

    /// Taux de conversion de `EAT` (E.4).
    pub fn eat_rate(&self) -> i64 {
        self.world.eat_rate
    }

    /// Vrai si la case est murée ; `None` hors de la grille.
    pub fn wall_at(&self, x: u16, y: u16) -> Option<bool> {
        self.world.wall_at(x, y)
    }

    /// Ressource présente sur la case ; `None` hors de la grille.
    pub fn resource_at(&self, x: u16, y: u16) -> Option<i64> {
        self.world.resource_at(x, y)
    }
}
