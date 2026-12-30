//! Capteurs E.3 de l'arène.

use palestre::arena::{Arena, ArenaConfig};
use palestre::fault::Fault;
use palestre::pbc::{Instr, Program};

fn program(instructions: &[Instr]) -> Program {
    let mut code = Vec::new();
    for instr in instructions {
        instr.encode(&mut code);
    }
    Program::new(vec![], code).unwrap()
}

fn sense_rw(sensor: u8) -> Program {
    program(&[Instr::Sense(sensor), Instr::Store(0), Instr::Halt])
}

fn new_arena() -> Arena {
    Arena::new(ArenaConfig::default()).unwrap()
}

fn add_idler(arena: &mut Arena) -> u8 {
    arena
        .add_agent(program(&[Instr::Halt]), 7, 7, 1000)
        .unwrap()
}

fn memory0(arena: &Arena, id: u8) -> i64 {
    arena.memory(id).unwrap()[0]
}

#[test]
fn basic_sensors_read_agent_world_and_turn() {
    let mut arena = Arena::new(ArenaConfig {
        turns_max: 10,
        ..ArenaConfig::default()
    })
    .unwrap();
    arena.set_resource(2, 3, 7).unwrap();
    let id = arena
        .add_agent(
            program(&[
                Instr::Sense(0),
                Instr::Store(0),
                Instr::Sense(1),
                Instr::Store(1),
                Instr::Sense(2),
                Instr::Store(2),
                Instr::Sense(3),
                Instr::Store(3),
                Instr::Sense(4),
                Instr::Store(4),
                Instr::Sense(5),
                Instr::Store(5),
                Instr::Sense(6),
                Instr::Store(6),
                Instr::Sense(10),
                Instr::Store(7),
                Instr::Sense(11),
                Instr::Store(8),
                Instr::Sense(12),
                Instr::Store(9),
                Instr::Halt,
            ]),
            2,
            3,
            50,
        )
        .unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    let memory = arena.memory(id).unwrap();
    assert_eq!(memory[0], 2);
    assert_eq!(memory[1], 3);
    assert_eq!(memory[2], 50);
    assert_eq!(memory[3], 0);
    assert_eq!(memory[4], 7);
    assert_eq!(memory[5], 1);
    assert_eq!(memory[6], 0);
    assert_eq!(memory[7], 7);
    assert_eq!(memory[8], 7);
    assert_eq!(memory[9], 10);
    assert_eq!(arena.last_reports()[0].fault, None);
}

#[test]
fn manhattan_distance_to_living_agent() {
    let mut arena = new_arena();
    let id = arena.add_agent(sense_rw(7), 0, 0, 50).unwrap();
    arena.add_agent(program(&[Instr::Halt]), 3, 4, 50).unwrap();
    arena.play_turn();
    assert_eq!(memory0(&arena, id), 7);
}

#[test]
fn manhattan_distance_is_minus_one_when_other_is_dead() {
    let mut arena = new_arena();
    arena.add_agent(program(&[Instr::Halt]), 0, 0, 1).unwrap();
    let sensor = arena.add_agent(sense_rw(7), 5, 5, 50).unwrap();
    arena.play_turn();
    assert_eq!(memory0(&arena, sensor), -1);
}

#[test]
fn blocked_mask_counts_edges_and_walls() {
    let mut arena = new_arena();
    let id = arena.add_agent(sense_rw(8), 0, 0, 50).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(memory0(&arena, id), 9);

    let mut arena = new_arena();
    arena.set_wall(1, 0).unwrap();
    let id = arena.add_agent(sense_rw(8), 0, 0, 50).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(memory0(&arena, id), 11);
}

#[test]
fn resource_mask_reports_presence_only() {
    let mut arena = new_arena();
    arena.set_resource(1, 0, 5).unwrap();
    arena.set_resource(0, 1, 3).unwrap();
    let id = arena.add_agent(sense_rw(9), 0, 0, 50).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(memory0(&arena, id), 6);
}

#[test]
fn agent_mask_reports_living_neighbours() {
    let mut arena = new_arena();
    let id = arena.add_agent(sense_rw(13), 0, 0, 50).unwrap();
    arena.add_agent(program(&[Instr::Halt]), 1, 0, 50).unwrap();
    arena.play_turn();
    assert_eq!(memory0(&arena, id), 2);
}

#[test]
fn agent_mask_ignores_dead_agents() {
    let mut arena = new_arena();
    arena.add_agent(program(&[Instr::Halt]), 1, 0, 1).unwrap();
    let sensor = arena.add_agent(sense_rw(13), 0, 0, 50).unwrap();
    arena.play_turn();
    assert_eq!(memory0(&arena, sensor), 0);
}

#[test]
fn unknown_sensor_is_bad_sensor() {
    for sensor in [14u8, 255] {
        let mut arena = new_arena();
        let id = arena.add_agent(sense_rw(sensor), 0, 0, 50).unwrap();
        add_idler(&mut arena);
        arena.play_turn();
        let report = arena.last_reports()[0];
        assert_eq!(report.agent, id);
        assert_eq!(report.fault, Some(Fault::BadSensor), "capteur {sensor}");
        assert_eq!(arena.memory(id).unwrap()[0], 0);
    }
}
