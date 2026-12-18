# Plan: x

**Spec:** `docs/superpowers/specs/x.md`

## Cierre de ola

- `cargo test` → verde = ok

## Mutación

- `.`: manual

## Recursos compartidos

ninguno

### Task 1: Algo

**Files:**
- Create: `a.rs`

**Tests:**
- `t_uno`: `a` da `b`. Falla si x.

**Verificación:** `cargo test` → verde

### Task 2: Docs

**Files:**
- Modify: `b.md`

**Tests:** ninguno

**Verificación:** `grep -c regla b.md` → 1

### Task 3: Antiguo

**Files:**
- Modify: `c.md`

**Tests:** n/a — forma antigua, sigue valiendo

**Verificación:**
- `test -s c.md` → exit 0
