//! Arène locale — annexe E.
//!
//! Le module est découpé en trois responsabilités :
//!
//! * `world` — le monde (`World`), les agents, le tour E.2 (instantané, restauration sur
//!   faute, décrément d'énergie, mort), la fin de partie et le départage E.5 ;
//! * `env` — les capteurs E.3 et les actions E.4, derrière le trait `Env` de la VM ;
//! * `duel` — le match de démonstration `idler` contre agent mobile (`demo_arena`).
//!
//! C'est ici, et non dans la machine, que l'atomicité du tour (invariant 3) est appliquée :
//! la machine rend sa mémoire telle quelle, l'arène décide de la garder ou de la jeter,
//! en réinjectant l'instantané par `Machine::set_memory`.

mod duel;
mod env;
mod world;

pub use duel::demo_arena;
pub use world::{Agent, AgentReport, Arena, ArenaConfig, ArenaError, TurnSummary};
