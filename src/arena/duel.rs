//! Match de démonstration : `idler` contre un agent mobile (MVP README §2, point 3).

use crate::pbc::{Instr, Program};

use super::world::{Arena, ArenaConfig, ArenaError, DEFAULT_SEED};

fn assemble(instructions: &[Instr]) -> Result<Program, ArenaError> {
    let mut code = Vec::new();
    for instr in instructions {
        instr.encode(&mut code);
    }
    Program::new(vec![], code).map_err(|_| ArenaError::InvalidProgram)
}

/// Construit l'arène de démonstration : `idler` (agent 0) contre un rover (agent 1).
///
/// L'agent 0 reste immobile (`HALT`), l'agent 1 tente `MOVE` vers l'est à chaque tour.
/// La grille 8 × 8, l'énergie initiale 50 et `turns_max = 20` par défaut font gagner
/// `idler` au départage par l'énergie (E.5) : les deux ont `carried = 0`, mais le rover a
/// payé ses déplacements réussis.
pub fn demo_arena(turns_max: Option<u32>, seed: Option<u64>) -> Result<Arena, ArenaError> {
    let config = ArenaConfig {
        turns_max: turns_max.unwrap_or(20),
        seed: seed.unwrap_or(DEFAULT_SEED),
        ..ArenaConfig::default()
    };
    let mut arena = Arena::new(config)?;
    arena.set_resource(2, 0, 10)?;
    arena.set_resource(5, 0, 10)?;
    let idler = assemble(&[Instr::Halt])?;
    let rover = assemble(&[Instr::PushI16(1), Instr::Act(0), Instr::Halt])?;
    arena.add_agent(idler, 0, 7, config.initial_energy)?;
    arena.add_agent(rover, 0, 0, config.initial_energy)?;
    Ok(arena)
}
