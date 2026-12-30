//! Tour E.2, atomicité, mémoire persistante, mort et fin de partie E.5.

use palestre::arena::{Arena, ArenaConfig};
use palestre::fault::Fault;
use palestre::pbc::{Instr, Program};
use palestre::vm::Action;

fn program(instructions: &[Instr]) -> Program {
    let mut code = Vec::new();
    for instr in instructions {
        instr.encode(&mut code);
    }
    Program::new(vec![], code).unwrap()
}

fn act_program(kind: u8, arg: i16) -> Program {
    program(&[Instr::PushI16(arg), Instr::Act(kind), Instr::Halt])
}

fn new_arena() -> Arena {
    Arena::new(ArenaConfig::default()).unwrap()
}

fn add_idler(arena: &mut Arena) -> u8 {
    arena
        .add_agent(program(&[Instr::Halt]), 7, 7, 1000)
        .unwrap()
}

#[test]
fn fault_restores_memory_and_position() {
    let mut arena = new_arena();
    let id = arena
        .add_agent(
            program(&[
                Instr::PushI16(42),
                Instr::Store(0),
                Instr::PushI16(1),
                Instr::Act(0),
                Instr::Sense(14),
                Instr::Halt,
            ]),
            0,
            0,
            10,
        )
        .unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    let agent = arena.agent(id).unwrap();
    assert_eq!((agent.x, agent.y), (0, 0));
    assert_eq!(agent.energy, 9);
    assert_eq!(arena.memory(id).unwrap()[0], 0);
    let report = arena.last_reports()[0];
    assert_eq!(report.fault, Some(Fault::BadSensor));
    assert_eq!(
        report.action,
        Some(Action {
            kind: 0,
            arg: 1,
            ok: true
        })
    );
}

#[test]
fn fault_restores_resources_and_carried() {
    let mut arena = new_arena();
    arena.set_resource(0, 0, 10).unwrap();
    let id = arena
        .add_agent(
            program(&[
                Instr::PushI16(42),
                Instr::Store(0),
                Instr::PushI16(0),
                Instr::Act(1),
                Instr::Sense(14),
                Instr::Halt,
            ]),
            0,
            0,
            10,
        )
        .unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    let agent = arena.agent(id).unwrap();
    assert_eq!(agent.carried, 0);
    assert_eq!(agent.energy, 9);
    assert_eq!(arena.resource_at(0, 0), Some(10));
    assert_eq!(arena.memory(id).unwrap()[0], 0);
    let report = arena.last_reports()[0];
    assert_eq!(report.fault, Some(Fault::BadSensor));
    assert_eq!(
        report.action,
        Some(Action {
            kind: 1,
            arg: 0,
            ok: true
        })
    );
}

#[test]
fn energy_decrements_even_on_fault() {
    let mut arena = new_arena();
    let id = arena
        .add_agent(program(&[Instr::Sense(14), Instr::Halt]), 0, 0, 10)
        .unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(arena.agent(id).unwrap().energy, 9);
    assert_eq!(arena.last_reports()[0].fault, Some(Fault::BadSensor));
}

#[test]
fn fault_does_not_stop_other_agents() {
    let mut arena = new_arena();
    let faulty = arena
        .add_agent(program(&[Instr::Sense(14), Instr::Halt]), 0, 0, 10)
        .unwrap();
    let mover = arena.add_agent(act_program(0, 1), 5, 5, 10).unwrap();
    arena.play_turn();
    assert_eq!(arena.agent(faulty).unwrap().energy, 9);
    assert_eq!(arena.agent(mover).unwrap().x, 6);
    assert_eq!(arena.agent(mover).unwrap().energy, 8);
}

#[test]
fn death_drops_carried_resources() {
    let mut arena = new_arena();
    arena.set_resource(0, 0, 10).unwrap();
    let id = arena.add_agent(act_program(1, 0), 0, 0, 1).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    let agent = arena.agent(id).unwrap();
    assert!(!agent.alive);
    assert_eq!(agent.carried, 0);
    assert_eq!(agent.energy, 0);
    assert_eq!(arena.resource_at(0, 0), Some(10));
}

#[test]
fn turn_decrement_kills_idle_agent() {
    let mut arena = new_arena();
    let id = arena.add_agent(program(&[Instr::Halt]), 0, 0, 1).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    let agent = arena.agent(id).unwrap();
    assert!(!agent.alive);
    assert_eq!(agent.energy, 0);
    assert_eq!(arena.resource_at(0, 0), Some(0));
}

#[test]
fn memory_persists_across_turns() {
    let mut arena = new_arena();
    let id = arena
        .add_agent(
            program(&[
                Instr::Load(0),
                Instr::PushI16(1),
                Instr::Add,
                Instr::Store(0),
                Instr::Halt,
            ]),
            0,
            0,
            50,
        )
        .unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(arena.memory(id).unwrap()[0], 1);
    arena.play_turn();
    assert_eq!(arena.memory(id).unwrap()[0], 2);
}

#[test]
fn agents_act_in_increasing_id_order() {
    let mut arena = new_arena();
    let first = arena.add_agent(act_program(0, 1), 0, 0, 10).unwrap();
    let second = arena.add_agent(act_program(0, 3), 2, 0, 10).unwrap();
    arena.play_turn();
    assert_eq!(
        (arena.agent(first).unwrap().x, arena.agent(first).unwrap().y),
        (1, 0)
    );
    assert_eq!(arena.agent(second).unwrap().x, 2);
    assert_eq!(arena.agent(first).unwrap().energy, 8);
    assert_eq!(arena.agent(second).unwrap().energy, 9);
    assert_eq!(arena.last_reports()[0].action.map(|a| a.ok), Some(true));
    assert_eq!(arena.last_reports()[1].action.map(|a| a.ok), Some(false));
}

#[test]
fn game_ends_at_turns_max_with_a_tie() {
    let mut arena = Arena::new(ArenaConfig {
        turns_max: 3,
        ..ArenaConfig::default()
    })
    .unwrap();
    let first = arena.add_agent(program(&[Instr::Halt]), 0, 0, 50).unwrap();
    let second = arena.add_agent(program(&[Instr::Halt]), 7, 7, 50).unwrap();
    assert!(!arena.play_turn().finished);
    assert!(!arena.play_turn().finished);
    let last = arena.play_turn();
    assert!(last.finished);
    assert_eq!(last.turn, 3);
    assert_eq!(last.winner, None);
    assert_eq!(arena.agent(first).unwrap().energy, 47);
    assert_eq!(arena.agent(second).unwrap().energy, 47);
}

#[test]
fn last_survivor_wins() {
    let mut arena = new_arena();
    let first = arena.add_agent(program(&[Instr::Halt]), 0, 0, 10).unwrap();
    let second = arena.add_agent(program(&[Instr::Halt]), 7, 7, 1).unwrap();
    let summary = arena.play_turn();
    assert!(summary.finished);
    assert_eq!(summary.winner, Some(first));
    assert!(!arena.agent(second).unwrap().alive);
}

#[test]
fn carried_beats_energy() {
    let mut arena = Arena::new(ArenaConfig {
        turns_max: 1,
        ..ArenaConfig::default()
    })
    .unwrap();
    arena.set_resource(0, 0, 10).unwrap();
    let harvester = arena.add_agent(act_program(1, 0), 0, 0, 10).unwrap();
    let rich = arena.add_agent(program(&[Instr::Halt]), 7, 7, 100).unwrap();
    let summary = arena.play_turn();
    assert!(summary.finished);
    assert_eq!(summary.winner, Some(harvester));
    assert_eq!(arena.agent(harvester).unwrap().carried, 5);
    assert_eq!(arena.agent(harvester).unwrap().energy, 9);
    assert_eq!(arena.agent(rich).unwrap().energy, 99);
}

#[test]
fn energy_tiebreaks_equal_carried() {
    let mut arena = Arena::new(ArenaConfig {
        turns_max: 1,
        ..ArenaConfig::default()
    })
    .unwrap();
    let first = arena.add_agent(program(&[Instr::Halt]), 0, 0, 10).unwrap();
    arena.add_agent(program(&[Instr::Halt]), 7, 7, 5).unwrap();
    let summary = arena.play_turn();
    assert!(summary.finished);
    assert_eq!(summary.winner, Some(first));
}
