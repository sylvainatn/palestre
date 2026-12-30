//! Capteurs E.3 et actions E.4 derrière le trait `Env`.

use std::convert::Infallible;

use crate::fault::Fault;
use crate::vm::Env;

use super::world::{Agent, World};

/// Les quatre directions de `MOVE`/`SENSE`, dans l'ordre des bits : nord, est, sud, ouest.
const DIRECTIONS: [(i16, i16); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Adaptateur qui répond à `SENSE`, `ACT` et `RAND` depuis le monde (E.3, E.4).
pub(crate) struct WorldEnv<'a> {
    world: &'a mut World,
    agent: usize,
}

impl<'a> WorldEnv<'a> {
    pub(crate) fn new(world: &'a mut World, agent: usize) -> Self {
        Self { world, agent }
    }
}

impl Env for WorldEnv<'_> {
    type Error = Infallible;

    fn sense(&mut self, sensor: u8) -> Result<Result<i64, Fault>, Infallible> {
        Ok(sense(self.world, self.agent, sensor))
    }

    fn act(&mut self, kind: u8, arg: i64) -> Result<bool, Infallible> {
        Ok(act(self.world, self.agent, kind, arg))
    }

    fn rand(&mut self) -> Result<i64, Infallible> {
        Ok(self.world.rng.next_i64())
    }
}

fn neighbor(world: &World, x: u16, y: u16, dir: usize) -> Option<(u16, u16)> {
    let (dx, dy) = *DIRECTIONS.get(dir)?;
    let nx = i64::from(x) + i64::from(dx);
    let ny = i64::from(y) + i64::from(dy);
    let nx = u16::try_from(nx).ok()?;
    let ny = u16::try_from(ny).ok()?;
    if nx > world.x_max || ny > world.y_max {
        return None;
    }
    Some((nx, ny))
}

fn mask<F>(world: &World, agent: &Agent, out_of_grid: bool, predicate: F) -> i64
where
    F: Fn(&World, u16, u16) -> bool,
{
    let mut mask = 0i64;
    for dir in 0..DIRECTIONS.len() {
        let set = match neighbor(world, agent.x, agent.y, dir) {
            None => out_of_grid,
            Some((x, y)) => predicate(world, x, y),
        };
        if set {
            mask |= 1i64 << dir;
        }
    }
    mask
}

fn other_distance(world: &World, agent_index: usize) -> Option<i64> {
    let agent = world.agents.get(agent_index)?;
    world.agents.iter().enumerate().find_map(|(index, other)| {
        if index != agent_index && other.alive {
            let dx = i64::from(agent.x) - i64::from(other.x);
            let dy = i64::from(agent.y) - i64::from(other.y);
            Some(dx.abs() + dy.abs())
        } else {
            None
        }
    })
}

fn sense(world: &World, agent_index: usize, sensor: u8) -> Result<i64, Fault> {
    let agent = match world.agents.get(agent_index) {
        Some(agent) => agent,
        None => return Err(Fault::BadSensor),
    };
    let value = match sensor {
        0 => i64::from(agent.x),
        1 => i64::from(agent.y),
        2 => agent.energy,
        3 => agent.carried,
        4 => world.resource_at(agent.x, agent.y).unwrap_or(0),
        5 => i64::from(world.turn),
        6 => i64::from(agent.id),
        7 => other_distance(world, agent_index).unwrap_or(-1),
        8 => mask(world, agent, true, |world, x, y| {
            world.wall_at(x, y).unwrap_or(true)
        }),
        9 => mask(world, agent, false, |world, x, y| {
            !world.wall_at(x, y).unwrap_or(true) && world.resource_at(x, y).unwrap_or(0) > 0
        }),
        10 => i64::from(world.x_max),
        11 => i64::from(world.y_max),
        12 => i64::from(world.turns_max),
        13 => mask(world, agent, false, |world, x, y| {
            world
                .agents
                .iter()
                .any(|other| other.alive && other.x == x && other.y == y)
        }),
        _ => return Err(Fault::BadSensor),
    };
    Ok(value)
}

fn act(world: &mut World, agent_index: usize, kind: u8, arg: i64) -> bool {
    match kind {
        0 => move_agent(world, agent_index, arg),
        1 => take(world, agent_index),
        2 => drop_resources(world, agent_index, arg),
        3 => eat(world, agent_index, arg),
        _ => false,
    }
}

fn move_agent(world: &mut World, agent_index: usize, arg: i64) -> bool {
    let (x, y) = match world.agents.get(agent_index) {
        Some(agent) => (agent.x, agent.y),
        None => return false,
    };
    let dir = match usize::try_from(arg) {
        Ok(dir) if dir < DIRECTIONS.len() => dir,
        _ => return false,
    };
    let (nx, ny) = match neighbor(world, x, y, dir) {
        Some(position) => position,
        None => return false,
    };
    if world.wall_at(nx, ny).unwrap_or(true) {
        return false;
    }
    let occupied = world.agents.iter().enumerate().any(|(index, agent)| {
        index != agent_index && agent.alive && agent.x == nx && agent.y == ny
    });
    if occupied {
        return false;
    }
    if let Some(agent) = world.agents.get_mut(agent_index) {
        agent.x = nx;
        agent.y = ny;
        agent.energy = agent.energy.wrapping_sub(1);
    }
    true
}

fn take(world: &mut World, agent_index: usize) -> bool {
    let (x, y) = match world.agents.get(agent_index) {
        Some(agent) => (agent.x, agent.y),
        None => return false,
    };
    let cell = match world.cell_index(x, y) {
        Some(cell) => cell,
        None => return false,
    };
    let available = world.resources.get(cell).copied().unwrap_or(0);
    let taken = available.min(5);
    if let Some(resource) = world.resources.get_mut(cell) {
        *resource = resource.saturating_sub(taken);
    }
    if let Some(agent) = world.agents.get_mut(agent_index) {
        agent.carried = agent.carried.wrapping_add(taken);
    }
    true
}

fn drop_resources(world: &mut World, agent_index: usize, arg: i64) -> bool {
    if arg < 0 {
        return false;
    }
    let (x, y) = match world.agents.get(agent_index) {
        Some(agent) => (agent.x, agent.y),
        None => return false,
    };
    let cell = match world.cell_index(x, y) {
        Some(cell) => cell,
        None => return false,
    };
    let carried = match world.agents.get(agent_index) {
        Some(agent) => agent.carried,
        None => return false,
    };
    let dropped = arg.min(carried);
    if let Some(agent) = world.agents.get_mut(agent_index) {
        agent.carried = agent.carried.wrapping_sub(dropped);
    }
    if let Some(resource) = world.resources.get_mut(cell) {
        *resource = resource.wrapping_add(dropped);
    }
    true
}

fn eat(world: &mut World, agent_index: usize, arg: i64) -> bool {
    if arg < 0 {
        return false;
    }
    let carried = match world.agents.get(agent_index) {
        Some(agent) => agent.carried,
        None => return false,
    };
    let eaten = arg.min(carried);
    let gain = world.eat_rate.wrapping_mul(eaten);
    if let Some(agent) = world.agents.get_mut(agent_index) {
        agent.carried = agent.carried.wrapping_sub(eaten);
        agent.energy = agent.energy.wrapping_add(gain);
    }
    true
}
