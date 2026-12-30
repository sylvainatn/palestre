//! Binaire `palestre` : point d'entrée en ligne de commande.
//!
//! La seule sous-commande exigée par le sujet (README §2) est `exec --listen <adresse>`.
//! Les outils de développement (`run`, `asm`, `disasm`, `match`, `replay`) viendront s'y ajouter.

#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing
    )
)]

use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "palestre",
    version,
    about = "Machine à agents déterministe — PBC v1"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Démarre le serveur d'exécution distante (annexe K) sur l'adresse donnée.
    Exec {
        /// Adresse d'écoute, par exemple `127.0.0.1:9000`.
        #[arg(long)]
        listen: String,
    },
    /// Joue le match de démonstration `idler` contre un agent mobile.
    Match {
        /// Nombre de tours à jouer (20 par défaut).
        #[arg(long)]
        turns: Option<u32>,
        /// Graine du générateur de `RAND` (fixe par défaut).
        #[arg(long)]
        seed: Option<u64>,
    },
}

/// Le binaire ne panique pas plus que la bibliothèque : toute erreur remonte ici,
/// s'affiche sur la sortie d'erreur et devient un code de sortie non nul.
fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("palestre: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Command::Exec { listen } => {
            let addr: std::net::SocketAddr = listen
                .parse()
                .map_err(|err| format!("adresse `{listen}` invalide : {err}"))?;
            palestre::net::serve(addr).map_err(|err| format!("serveur : {err}"))
        },
        Command::Match { turns, seed } => {
            let mut arena =
                palestre::arena::demo_arena(turns, seed).map_err(|err| format!("match : {err}"))?;
            while !arena.is_finished() {
                let summary = arena.play_turn();
                print_turn(&arena, summary);
            }
            print_winner(&arena);
            Ok(())
        }
    }
}

fn print_turn(arena: &palestre::arena::Arena, summary: palestre::arena::TurnSummary) {
    println!("--- tour {} ---", summary.turn);
    for agent in arena.agents() {
        println!(
            "agent {} : ({}, {}) énergie={} porté={} vivant={}",
            agent.id, agent.x, agent.y, agent.energy, agent.carried, agent.alive
        );
    }
}

fn print_winner(arena: &palestre::arena::Arena) {
    match arena.winner() {
        Some(id) => println!("vainqueur : agent {id}"),
        None => println!("match nul"),
    }
}
