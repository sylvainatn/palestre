//! Actions E.4 de l'arène.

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

/// Tour 1 : `TAKE` ; tour 2 et suivants : `ACT kind arg` (dépend de `SENSE 5`).
fn alternate_program(kind: u8, arg: i16) -> Program {
    program(&[
        Instr::Sense(5),
        Instr::PushI16(1),
        Instr::Eq,
        Instr::Jz(6),
        Instr::PushI16(0),
        Instr::Act(1),
        Instr::Halt,
        Instr::JumpDest,
        Instr::PushI16(arg),
        Instr::Act(kind),
        Instr::Halt,
    ])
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
fn move_success_moves_and_costs_energy() {
    let mut arena = new_arena();
    let id = arena.add_agent(act_program(0, 1), 0, 0, 10).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    let agent = arena.agent(id).unwrap();
    assert_eq!((agent.x, agent.y), (1, 0));
    assert_eq!(agent.energy, 8);
    let report = arena.last_reports()[0];
    assert_eq!(report.fault, None);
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
fn move_out_of_grid_or_wall_or_occupied_fails() {
    // Hors grille.
    let mut arena = new_arena();
    let id = arena.add_agent(act_program(0, 3), 0, 0, 10).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(
        (arena.agent(id).unwrap().x, arena.agent(id).unwrap().y),
        (0, 0)
    );
    assert_eq!(arena.agent(id).unwrap().energy, 9);
    assert_eq!(arena.last_reports()[0].action.map(|a| a.ok), Some(false));

    // Mur.
    let mut arena = new_arena();
    arena.set_wall(1, 0).unwrap();
    let id = arena.add_agent(act_program(0, 1), 0, 0, 10).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(arena.agent(id).unwrap().x, 0);
    assert_eq!(arena.last_reports()[0].action.map(|a| a.ok), Some(false));

    // Agent vivant.
    let mut arena = new_arena();
    let id = arena.add_agent(act_program(0, 1), 0, 0, 10).unwrap();
    arena
        .add_agent(program(&[Instr::Halt]), 1, 0, 1000)
        .unwrap();
    arena.play_turn();
    assert_eq!(arena.agent(id).unwrap().x, 0);
    assert_eq!(arena.last_reports()[0].action.map(|a| a.ok), Some(false));

    // Direction invalide : échec ordinaire, pas une faute.
    let mut arena = new_arena();
    let id = arena.add_agent(act_program(0, 4), 0, 0, 10).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(arena.agent(id).unwrap().x, 0);
    assert_eq!(arena.last_reports()[0].fault, None);
    assert_eq!(arena.last_reports()[0].action.map(|a| a.ok), Some(false));
}

#[test]
fn take_takes_at_most_five() {
    let mut arena = new_arena();
    arena.set_resource(0, 0, 10).unwrap();
    let id = arena.add_agent(act_program(1, 0), 0, 0, 10).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(arena.agent(id).unwrap().carried, 5);
    assert_eq!(arena.resource_at(0, 0), Some(5));
    assert_eq!(arena.agent(id).unwrap().energy, 9);
    arena.play_turn();
    assert_eq!(arena.agent(id).unwrap().carried, 10);
    assert_eq!(arena.resource_at(0, 0), Some(0));
    assert_eq!(arena.agent(id).unwrap().energy, 8);
}

#[test]
fn drop_clamps_to_carried() {
    let mut arena = new_arena();
    arena.set_resource(0, 0, 10).unwrap();
    let id = arena.add_agent(alternate_program(2, 2), 0, 0, 10).unwrap();
    add_idler(&mut arena);
    arena.play_turn(); // TAKE
    assert_eq!(arena.agent(id).unwrap().carried, 5);
    arena.play_turn(); // DROP 2
    assert_eq!(arena.agent(id).unwrap().carried, 3);
    assert_eq!(arena.resource_at(0, 0), Some(7));
    assert_eq!(
        arena.last_reports()[0].action,
        Some(Action {
            kind: 2,
            arg: 2,
            ok: true
        })
    );
}

#[test]
fn drop_negative_amount_fails() {
    let mut arena = new_arena();
    let id = arena.add_agent(act_program(2, -1), 0, 0, 10).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(arena.agent(id).unwrap().carried, 0);
    assert_eq!(arena.last_reports()[0].fault, None);
    assert_eq!(arena.last_reports()[0].action.map(|a| a.ok), Some(false));
}

#[test]
fn eat_converts_carried_to_energy() {
    let mut arena = new_arena();
    arena.set_resource(0, 0, 10).unwrap();
    let id = arena.add_agent(alternate_program(3, 2), 0, 0, 10).unwrap();
    add_idler(&mut arena);
    arena.play_turn(); // TAKE
    assert_eq!(arena.agent(id).unwrap().carried, 5);
    assert_eq!(arena.agent(id).unwrap().energy, 9);
    arena.play_turn(); // EAT 2
    assert_eq!(arena.agent(id).unwrap().carried, 3);
    assert_eq!(arena.agent(id).unwrap().energy, 28);
    assert_eq!(
        arena.last_reports()[0].action,
        Some(Action {
            kind: 3,
            arg: 2,
            ok: true
        })
    );
}

#[test]
fn eat_negative_amount_fails() {
    let mut arena = new_arena();
    let id = arena.add_agent(act_program(3, -1), 0, 0, 10).unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    assert_eq!(arena.agent(id).unwrap().energy, 9);
    assert_eq!(arena.last_reports()[0].fault, None);
    assert_eq!(arena.last_reports()[0].action.map(|a| a.ok), Some(false));
}

#[test]
fn act_kind_out_of_range_is_bad_action_without_record() {
    let mut arena = new_arena();
    let id = arena
        .add_agent(
            program(&[Instr::PushI16(0), Instr::Act(4), Instr::Halt]),
            0,
            0,
            10,
        )
        .unwrap();
    add_idler(&mut arena);
    arena.play_turn();
    let report = arena.last_reports()[0];
    assert_eq!(report.agent, id);
    assert_eq!(report.fault, Some(Fault::BadAction));
    assert_eq!(report.action, None);
    assert_eq!(arena.agent(id).unwrap().energy, 9);
}

#[test]
fn second_act_is_already_acted_and_world_is_restored() {
    let mut arena = new_arena();
    let id = arena
        .add_agent(
            program(&[
                Instr::PushI16(1),
                Instr::Act(0),
                Instr::Drop,
                Instr::Act(0),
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
    let report = arena.last_reports()[0];
    assert_eq!(report.fault, Some(Fault::AlreadyActed));
    assert_eq!(
        report.action,
        Some(Action {
            kind: 0,
            arg: 1,
            ok: true
        })
    );
}
