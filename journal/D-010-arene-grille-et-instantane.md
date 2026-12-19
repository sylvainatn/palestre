# D-010 — Arène : grille, tour E.2 et instantané

| Champ | Valeur |
|-------|--------|
| Identifiant | D-010 |
| Date | 2026-12-19 |
| Auteurs | Brouillon rédigé avec Cline à la demande de Vincent ; validation de l'équipe en attente |
| Statut | `proposée` |
| Commits | Aucun |
| Clauses | E.2–E.5 ; README §2 (MVP), §3 ; D-004, D-005, D-007 |

## 1. Contexte

`src/arena.rs` ne contient encore que sa documentation. L'arène est le seul endroit qui
applique l'annexe E :

* le monde : grille `0..=x_max` × `0..=y_max`, murs, ressources, agents ;
* le tour E.2 : instantané de l'agent **et du monde**, exécution, **restauration sur faute**,
  décrément d'énergie même en cas de faute, mort et dépôt des ressources portées ;
* les capteurs `SENSE 0..=13` (E.3) et les actions `MOVE`/`TAKE`/`DROP`/`EAT` (E.4),
  derrière le trait `Env` de la VM (D-004) ;
* la fin de partie et le départage (E.5) ;
* le match de démonstration `idler` contre un agent mobile (MVP README §2, point 3).

Le design du monde est **libre** (README §2), mais E.2–E.5 sont normatifs et le tour ne doit
pas allouer (README §3). La VM ne restaure pas la mémoire sur faute : `TurnResult.memory`
garde les écritures antérieures (B.1). C'est donc à l'arène de restaurer l'état de l'agent
depuis son instantané.

Un point de coordination avec la VM (zone de Shany) doit être décidé : `Machine` n'expose
aujourd'hui que `state()` (immuable). Pour remettre la mémoire d'un agent à son instantané
sans reconstruire une `Machine`, il faut un petit mutateur public dans `src/vm.rs`.

## 2. Options envisagées

### Option A — Monde cloné à chaque tour

`Arena` et `Agent` dérivent `Clone` ; on clone le monde avant l'exécution et on le réinstalle
en cas de faute.

* **Pour** : le plus simple à écrire et à expliquer.
* **Contre** : alloue et copie toute la grille et tous les agents à chaque tour, contraire à
  l'exigence « aucune allocation dans la boucle d'un tour ».

### Option B — Instantanés préalloués et réutilisés

On conserve des tampons persistants :

* `AgentSnapshot { x, y, energy, carried, alive, memory: [i64; 256] }` — `Copy`, sans
  allocation ;
* `resources_snapshot: Vec<u32>` alloué une fois, rempli par `copy_from_slice` avant le tour.

Les murs et les programmes sont immuables : ils ne sont jamais copiés. Seuls l'agent courant
et la grille de ressources changent pendant son tour. Les `Machine` des agents sont
persistantes (mémoire de l'agent + tampon de trace réutilisé).

* **Pour** : zéro allocation par tour, restauration bornée à la grille, facile à défendre.
* **Contre** : deux tampons à tenir cohérents ; nécessite un mutateur mémoire sur `Machine`.

### Option C — Grille en tableaux fixes

`[Cell; 64 * 64]` et nombre maximal d'agents fixe, tout en `Copy`.

* **Pour** : zéro allocation, aucune dépendance à la taille dynamique.
* **Contre** : bornes arbitraires (64×64, N agents) à justifier ; une grille plus grande
  imposerait de changer le type.

### Sous-décision — restaurer la mémoire détenue par `Machine`

* **B1 (recommandée)** : ajouter à `src/vm.rs` une méthode
  `Machine::set_memory(&mut self, memory: [i64; MEM_SIZE])` (ou `memory_mut`), avec son test
  unitaire. Petite addition, relue par Shany ; aucune allocation ; cohérente avec D-005/D-007
  qui laissent la restauration à l'arène.
* **B2** : ne pas toucher à `vm` ; en cas de faute seulement, remplacer la `Machine` de
  l'agent par `Machine::new(memoire_instantanee)`. Pas de conflit avec `vm`, mais alloue le
  tampon de trace (≈ 512 Kio) sur le chemin de faute, dans la boucle du tour.
* **B3** : reconstruire une `Machine` à chaque tour. Écartée : allocation à chaque tour.

### Paramètres de monde et aléa

Le monde de démonstration n'est pas normé par E ; l'ADR devra fixer et justifier :

* grille par défaut (par exemple `8 × 8`, `x_max = y_max = 7`), murs et ressources initiaux ;
* énergie initiale, `turns_max` (500 par défaut selon E.5), `eat_rate` (10 par défaut selon
  E.4), `gas_budget` (1000 usuel selon B.1) ;
* deux agents (E.3/E.4 parlent de « l'autre agent »), identifiants croissants ;
* `RAND` : générateur déterministe écrit à la main (LCG/xorshift) avec graine fixe, sans
  ajouter la crate `rand` au manifeste ;
* le match de démonstration : `idler` = `[HALT]` et un agent mobile construit avec
  `Instr::encode`, exposé par une sous-commande `palestre match`.

## 3. Ce que l'assistant IA a proposé

Cline a proposé et implémenté l'**option B** complétée par **B1** : instantanés préalloués et
réutilisés, et ajout de `Machine::set_memory(&mut self, [i64; MEM_SIZE])` dans `src/vm.rs`
(avec un test unitaire dans `src/vm/tests.rs`). Changement dans la zone de Shany, à relire.

Implémentation retenue :

* **Découpage** : `src/arena.rs` déclare `world`, `env`, `duel` ; l'API publique expose
  `Arena`, `ArenaConfig`, `ArenaError`, `Agent`, `AgentReport`, `TurnSummary` et `demo_arena`.
* **Monde** : `World` porte `x_max`, `y_max`, `walls: Vec<bool>`, `resources: Vec<i64>`,
  `agents: Vec<Agent>`, `turn`, `turns_max`, `eat_rate`, `gas_budget`, `rng`, l'instantané
  d'agent et `resources_snapshot`. `Arena` détient `World`, `programs: Vec<Program>` et une
  `Machine` par agent ; les programmes sont hors du monde pour ne jamais entrer dans un
  instantané. Deux agents au plus (`MAX_AGENTS = 2`), 65 536 cellules au plus.
* **Tour E.2** (`Arena::play_turn`) : `turn` incrémenté au début (1-based), agents traités par
  identifiant croissant, saut des morts. Pour chaque agent vivant : copie de `AgentSnapshot`
  (`Copy`, mémoire comprise) et de `resources` dans `resources_snapshot` ; exécution ; si
  faute, `World::restore` puis `Machine::set_memory` avec la mémoire de l'instantané ; dans
  tous les cas `energy -= 1` puis mort et dépôt de `carried` sur la case (E.2, étapes 5–6).
  Les `AgentReport` sont écrits dans un `Vec` de capacité 2, vidé à chaque tour, sans
  allocation. La fin de partie est testée après le passage de tous les agents (E.5).
* **Capteurs E.3** : `SENSE 0..=13` implantés exactement, y compris les trois masques
  directionnels (bord = mur pour `SENSE 8`, ressource > 0 pour `SENSE 9`, agent vivant pour
  `SENSE 13`), la distance de Manhattan à l'autre agent (`-1` s'il est mort), les constantes
  `x_max`/`y_max`/`turns_max`, et `BadSensor` pour tout autre numéro.
* **Actions E.4** : `MOVE` (échec ordinaire sur bord, mur, agent vivant ou direction invalide ;
  succès ⇒ `energy -= 1` en plus), `TAKE` plafonné à 5, `DROP` et `EAT` avec `min(arg, carried)`
  et échec sur `arg < 0`, `EAT` créditant `eat_rate × k`. Un échec d'action n'est pas une
  faute ; `BadAction` et `AlreadyActed` restent traités par la VM avant tout rappel.
* **Aléa** : xorshift64* déterministe écrit à la main, graine fixe par défaut, aucune crate
  ajoutée au manifeste.
* **Match de démonstration** (`demo_arena`) : grille 8 × 8, ressources en `(2,0)` et `(5,0)`,
  `idler` en `(0,7)` (`HALT`) et rover en `(0,0)` (`PUSHI16 1 ; ACT 0 ; HALT`, donc `MOVE`
  vers l'est) ; 20 tours par défaut, énergie initiale 50. Le rover réussit 7 déplacements puis
  reste bloqué au bord : `idler` gagne au départage par l'énergie (30 contre 23, `carried`
  égal à 0). CLI : `palestre match [--turns N] [--seed S]`.
* **Tests** : `tests/arena_sensors.rs` (8), `tests/arena_actions.rs` (9),
  `tests/arena_turns.rs` (12), `tests/arena_match.rs` (3) et un test unitaire `vm` pour
  `set_memory`.

### Validation effectuée

| Commande | Résultat |
|---|---|
| `cargo fmt --check` | exit `0` |
| `cargo clippy --all-targets -- -D warnings` | exit `0`, aucun avertissement |
| `cargo test` | exit `0`, **114 tests**, 0 échec |
| `cargo run -- match` | 20 tours, vainqueur `agent 0` (`idler`) |
| `cargo run -- match --turns 0` | `turns_max doit être au moins 1`, exit `1` |

Détail : 77 tests unitaires dans `src/lib.rs`, 32 tests d'intégration d'arène, 5 tests
d'intégration du corpus (65 cas toujours verts), 0 test dans `main.rs` et 0 doc-test.

Limites connues et assumées : deux agents au plus, `MAX_GRID_CELLS = 65 536` ; `TAKE` sur
une case vide, `DROP 0` et `EAT 0` réussissent sans effet (la spec ne les déclare pas en
échec) ; la VM alloue son tampon de trace à la construction de chaque `Machine`, c'est-à-dire
à l'ajout d'un agent et non pendant un tour.

## 4. Ce que nous avons décidé, et pourquoi

**Proposition à valider par l'équipe — aucune adoption humaine consignée à ce stade.**
L'implémentation retient l'**option B** et la **sous-option B1** (`Machine::set_memory`).

Raisons (formulées par l'assistant, à reprendre par Vincent en soutenance) :

* les instantanés préalloués évitent toute allocation dans la boucle du tour ;
* les `Machine` persistantes par agent réutilisent le tampon de trace d'un tour à l'autre ;
* `set_memory` est le seul point d'entrée nécessaire pour que l'arène applique E.2 sans
  modifier le cycle de la VM ni dupliquer sa mémoire ;
* les tests couvrent les cas limites de E.2 à E.5 : restauration de la mémoire, de la
  position, de `carried` et des ressources, décrément d'énergie sur faute, mort et dépôt,
  ordre des agents, départages et déterminisme du match.

Fichiers modifiés : `src/arena.rs`, `src/arena/{world,env,duel}.rs`, `src/main.rs`
(sous-commande `match`), `src/vm.rs` et `src/vm/tests.rs` (`set_memory`), `tests/arena_*.rs`,
`journal/README.md`. `src/vm.rs` appartient à Shany : la méthode `set_memory` doit être
relue et acceptée par lui avant fusion ; D-005/D-007 pourront être révisées pour le noter.

Validation humaine : _noms, date de la validation par l'équipe et réserves éventuelles, à
consigner ici._

## 5. Ce qui nous ferait changer d'avis

* Besoin d'une arène à plus de deux agents (bonus tournois) : définir « l'autre agent » de
  `SENSE 7` (le plus proche vivant ?) et relever `MAX_AGENTS`, avec un nouvel ADR.
* Grille réellement plus grande que 65 536 cellules : revoir `MAX_GRID_CELLS` ou passer à
  une représentation creuse.
* Shany préfère `memory_mut` à `set_memory`, ou juge l'ajout à `vm` inopportun : adapter
  l'appel sans changer l'arène ; en dernier recours B2 (remplacer la `Machine` sur faute).
* Un test de la spec montre que `TAKE` sur case vide ou `EAT 0` doit échouer : corriger
  `env.rs` et le documenter en révision.
* Un besoin d'historique de trace par agent dans l'arène : ajouter un tampon préalloué par
  agent plutôt qu'un `Vec` par tour.

## Révisions

_(aucune ; entrée ouverte avant l'implémentation de l'arène)_
