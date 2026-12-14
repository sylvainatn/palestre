# Shany — `vm`

## Fait (sur `master` depuis `d7bacf3`)

- [x] D-004 : contrat du trait `Env` (`SENSE`, `ACT`, `RAND`)
- [x] D-005 : état de la machine et cycle B.2
- [x] Table de gaz centralisée, tests `OutOfGas`
- [x] D-006 : pile, arithmétique enveloppante, logique, comparaisons
- [x] D-007 : mémoire, sauts (B.4, `JUMPDEST`), appels
- [x] D-008 : branchement de `SENSE`, `ACT`, `RAND` sur `Env`, trace
- [x] Tous les cas `corpus/` passent (harnais de Sylvain, D-009 : 65 cas rejoués, 0 ignoré)
- [x] Les 16 fautes de B.5 sont couvertes chacune par un test (`tests/fault_coverage.rs`)

## À faire

- [ ] Faire passer D-004 à D-008 de `proposée` à `adoptée` avec l'équipe (section 4 de chaque ADR)

## Relectures

- Relire le harnais de corpus (Sylvain) et l'utilisation de `Env` par l'arène et le serveur (Vincent)
