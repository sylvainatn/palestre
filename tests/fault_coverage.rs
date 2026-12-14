//! Couverture des seize fautes de B.5 : chacune est provoquée par un programme minimal exécuté
//! sur la vraie machine, puis comparée à la faute attendue.
//!
//! Le `match` de [`scenario`] est **exhaustif** sur [`Fault`] : ajouter une dix-septième faute
//! ne compile plus tant qu'aucun scénario ne la couvre.

use std::convert::Infallible;
use std::num::NonZeroU16;

use palestre::fault::Fault;
use palestre::pbc::{Instr, Program};
use palestre::vm::{Env, Machine, CALL_STACK_SIZE, MEM_SIZE, STACK_SIZE};

/// Environnement minimal : `SENSE` refuse tout capteur, `ACT` réussit, `RAND` rend `0`.
struct Refusing;

impl Env for Refusing {
    type Error = Infallible;

    fn sense(&mut self, _: u8) -> Result<Result<i64, Fault>, Infallible> {
        Ok(Err(Fault::BadSensor))
    }
    fn act(&mut self, _: u8, _: i64) -> Result<bool, Infallible> {
        Ok(true)
    }
    fn rand(&mut self) -> Result<i64, Infallible> {
        Ok(0)
    }
}

fn assemble(instrs: &[Instr]) -> Vec<u8> {
    let mut code = Vec::new();
    for instr in instrs {
        instr.encode(&mut code);
    }
    code
}

/// Un programme brut (octets de code), un budget, et la faute que son exécution doit lever.
struct Scenario {
    constants: Vec<i64>,
    code: Vec<u8>,
    budget: u16,
}

fn scenario(fault: Fault) -> Option<Scenario> {
    let plain = |code: Vec<u8>| Scenario {
        constants: vec![],
        code,
        budget: 1000,
    };
    Some(match fault {
        // Erreur de chargement, pas d'exécution : couverte à part.
        Fault::BadHeader => return None,
        Fault::BadConst => plain(assemble(&[Instr::Const(0), Instr::Halt])),
        Fault::BadOpcode => plain(vec![0xFF]),
        Fault::Truncated => plain(vec![0x01]),
        // `JUMPDEST` est le dernier octet : le pas suivant lit hors du code.
        Fault::PcOutOfRange => plain(assemble(&[Instr::JumpDest])),
        // Cible `pc + 3 + 0 = 3`, hors du code.
        Fault::BadJump => plain(assemble(&[Instr::Jmp(0), Instr::Halt])),
        Fault::StackUnderflow => plain(assemble(&[Instr::Drop, Instr::Halt])),
        Fault::StackOverflow => {
            let mut instrs = vec![Instr::PushI16(0); STACK_SIZE + 1];
            instrs.push(Instr::Halt);
            plain(assemble(&instrs))
        }
        // `JUMPDEST` puis un `CALL` vers lui-même : une adresse de retour de plus à chaque tour.
        Fault::CallStackOverflow => {
            assert_eq!(CALL_STACK_SIZE, 16);
            plain(assemble(&[Instr::JumpDest, Instr::Call(-4), Instr::Halt]))
        }
        Fault::CallStackUnderflow => plain(assemble(&[Instr::Return, Instr::Halt])),
        // Un PUSHI16 coûte 1 : le second n'est pas payable avec un budget de 1.
        Fault::OutOfGas => Scenario {
            budget: 1,
            ..plain(assemble(&[
                Instr::PushI16(0),
                Instr::PushI16(0),
                Instr::Halt,
            ]))
        },
        Fault::DivByZero => plain(assemble(&[
            Instr::PushI16(1),
            Instr::PushI16(0),
            Instr::Div,
            Instr::Halt,
        ])),
        Fault::OutOfBounds => plain(assemble(&[
            Instr::PushI16(i16::try_from(MEM_SIZE).unwrap()),
            Instr::LoadX,
            Instr::Halt,
        ])),
        Fault::BadSensor => plain(assemble(&[Instr::Sense(200), Instr::Halt])),
        Fault::BadAction => plain(assemble(&[Instr::Act(4), Instr::Halt])),
        Fault::AlreadyActed => plain(assemble(&[
            Instr::PushI16(0),
            Instr::Act(0),
            Instr::Drop,
            Instr::PushI16(0),
            Instr::Act(0),
            Instr::Halt,
        ])),
    })
}

#[test]
fn every_fault_of_b5_is_raised_by_a_minimal_program() {
    for fault in Fault::ALL {
        let Some(case) = scenario(fault) else {
            continue;
        };
        let program = Program::new(case.constants, case.code).unwrap();
        let budget = NonZeroU16::new(case.budget).unwrap();
        let mut machine = Machine::default();
        let result = machine.run(&program, budget, &mut Refusing).unwrap();
        assert_eq!(result.fault, Some(fault), "scénario de {fault}");
    }
}

#[test]
fn bad_header_is_a_load_error_not_a_turn_fault() {
    // Magie fausse, fichier vide, version inconnue : refus de chargement uniquement.
    for bytes in [&b""[..], &b"XXXX"[..], &b"PBC\x00\x63\x00"[..]] {
        assert_eq!(Program::load(bytes).unwrap_err(), Fault::BadHeader);
    }
}

#[test]
fn scenarios_cover_exactly_the_sixteen_faults() {
    let covered = Fault::ALL
        .into_iter()
        .filter(|fault| scenario(*fault).is_some())
        .count();
    // Quinze fautes d'exécution ; `BadHeader` est la seizième, testée au chargement.
    assert_eq!(covered, 15);
    assert_eq!(Fault::ALL.len(), 16);
}
