# Cycle en V de Rusty CPC

Chaque niveau de conception (branche descendante) a son niveau de vérification
en miroir (branche montante). Chaque exigence ou élément de conception porte un
identifiant ; chaque test cite les identifiants qu'il vérifie (`// Vérifie : EX-EMU-001`).

```
 01 Exigences (EX-*)  ─────────────────────────────▶  Tests de recette (REC-*)
   02 Spécification système (SP-*)  ───────────▶  Tests système (SYS-*)
     03 Architecture (AR-*)  ──────────────▶  Tests d'intégration (INT-*)
       04 Conception détaillée (CD-*)  ─▶  Tests unitaires (TU)
                        Codage
```

| Niveau | Document | Vérifié par | Où vivent les tests |
|---|---|---|---|
| Exigences | [01-exigences.md](01-exigences.md) | Recette | Procédures manuelles + scripts, [05-recette.md](05-recette.md) |
| Spécification système | [02-specification-systeme.md](02-specification-systeme.md) | Tests système | `crates/*/tests/` (machine complète + ROMs réelles) |
| Architecture | [03-architecture.md](03-architecture.md) | Tests d'intégration | `crates/*/tests/` (plusieurs composants assemblés) |
| Conception détaillée | [04-conception/](04-conception/) | Tests unitaires | `#[cfg(test)] mod tests` dans chaque module |

La traçabilité est tenue dans [matrice-tracabilite.md](matrice-tracabilite.md).

## Règles de travail

1. **On descend avant de coder.** Pour chaque phase, on rédige ou complète les exigences, la spécification et la conception détaillée du composant. On écrit ensuite ses tests unitaires, et seulement après le code.
2. **Tests unitaires à chaque modification.** Un hook Claude Code (`.claude/hooks/run-unit-tests.sh`) lance `cargo test --workspace` après chaque modification d'un `.rs` ou d'un `Cargo.toml`. Un échec bloque et doit être corrigé avant de continuer.
3. **On remonte avant de clore une phase.** On exécute les tests d'intégration, puis les tests système (suites longues `--ignored`), puis la recette de la phase. Ensuite seulement : tag `phase-N`.
4. **Toute anomalie trouvée en remontant** est corrigée au niveau de conception d'où elle provient (le document d'abord, puis le test, puis le code).

La liste des phases et des cibles (application PC, Pi sous Linux, Pi natif) est dans [../feuille-de-route.md](../feuille-de-route.md).
