//! Match de démonstration et générateur déterministe de l'arène.

use palestre::arena::{demo_arena, Arena, ArenaConfig};
use palestre::pbc::{Instr, Program};

fn program(instructions: &[Instr]) -> Program {
    let mut code = Vec::new();
    for instr in instructions {
        instr.encode(&mut code);
    }
    Program::new(vec![], code).unwrap()
}

fn run_to_end(arena: &mut Arena) {
    while !arena.is_finished() {
        arena.play_turn();
    }
}

#[test]
fn demo_match_is_deterministic_and_idler_wins() {
    let mut first = demo_arena(None, None).unwrap();
    let mut second = demo_arena(None, None).unwrap();
    run_to_end(&mut first);
    run_to_end(&mut second);
    assert_eq!(first.agents(), second.agents());
    assert!(first.is_finished());
    assert_eq!(first.turn(), 20);
    assert_eq!(first.winner(), Some(0));
    let idler = first.agent(0).unwrap();
    let rover = first.agent(1).unwrap();
    assert_eq!((idler.x, idler.y), (0, 7));
    assert_eq!(idler.energy, 30);
    assert_eq!((rover.x, rover.y), (7, 0));
    assert_eq!(rover.energy, 23);
    assert!(idler.alive && rover.alive);
}

#[test]
fn demo_match_honours_turns_and_seed_options() {
    let mut arena = demo_arena(Some(3), Some(7)).unwrap();
    run_to_end(&mut arena);
    assert!(arena.is_finished());
    assert_eq!(arena.turn(), 3);
    assert_eq!(arena.winner(), Some(0));
    assert_eq!(arena.agent(0).unwrap().energy, 47);
    let rover = arena.agent(1).unwrap();
    assert_eq!((rover.x, rover.y), (3, 0));
    assert_eq!(rover.energy, 44);
}

#[test]
fn rand_is_deterministic_for_a_fixed_seed() {
    let build = |seed: u64| {
        let mut arena = Arena::new(ArenaConfig {
            seed,
            turns_max: 10,
            ..ArenaConfig::default()
        })
        .unwrap();
        let id = arena
            .add_agent(
                program(&[Instr::Rand, Instr::Store(0), Instr::Halt]),
                0,
                0,
                50,
            )
            .unwrap();
        arena
            .add_agent(program(&[Instr::Halt]), 7, 7, 1000)
            .unwrap();
        arena.play_turn();
        (id, arena.memory(id).unwrap()[0])
    };
    let (_, first) = build(123);
    let (_, second) = build(123);
    assert_eq!(first, second);
}
