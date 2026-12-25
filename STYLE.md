# Code style

Conventions for this crate. Most of these are **not** enforced by `rustfmt`
(only whitespace/wrapping is) — they're applied by hand and checked in review.
Run `cargo fmt` after editing; it must leave the file unchanged (`cargo fmt
--check` clean).

## File layout

Every `.rs` file is laid out in fixed sections, in this order. Omit any section
that's empty.

| Section | Contents |
|---------|----------|
| S0  | crate/module attributes — `#![feature(...)]`, `#![allow(...)]`, … |
| S1  | `mod` declarations |
| S2  | `use` imports |
| S3  | trait aliases — `trait Foo = ...;` |
| S4  | type aliases — `type Foo = ...;` |
| S5  | `const` |
| S6  | `static` |
| S7  | traits — `trait Foo { ... }` |
| S8  | types — `struct` / `enum` / `union` (+ their impls) |
| S9  | free functions |
| S10 | `fn main` |
| S11 | `#[cfg(test)] mod tests` |

A `//!` module doc comment, if present, is the file header: it sits at the very
top and is not a section.

**`mod` lines are grouped by visibility**: the `pub mod` block first, then a blank line and the
private `mod` block, alphabetical within each. Re-exports follow the same order: `pub use`, then
`pub(crate) use`.

**Crate and module roots are wiring only**: `lib.rs`, `main.rs` and `mod.rs` hold `mod` lines,
re-exports, and entry / start fns. A struct and its impls get their own file, even when only the root
uses them (the command line `Args` of `main.rs` may stay). A file grown large (~700 lines) is split
along its seams, a module per topic, rather than appended to.

## Separators

Sections — and each individual trait (S7) and type (S8) group — are divided by a
100-column banner comment:

```rust
/**************************************************************************************************/
```

Rules:

- One blank line above and below every banner.
- A banner sits **between** every pair of adjacent sections.
- In S7 and S8, every trait/type group additionally gets its own banner (see
  [Type groups](#type-groups-s8)).
- Items **within** any other section are *not* separated from each other — all
  the `const`s in S5 sit together under one banner. S9 is the exception: its
  `pub`/`pub(crate)`/`pub(super)` fns form one block and the private helpers the
  next, a banner between. Fns may also be grouped by purpose, one block each: a
  public fn followed by the private fns only it calls.
- **Every file ends with a trailing banner.**
- The first section has **no banner above it when it is the attributes (S0) or
  imports (S2) section** — the doc comment (if any) leads directly into it. Any
  other leading section (e.g. `mod`, or a types section in a file with no
  attributes/imports) does get a banner above it.

Because S0 goes above S1, the `mod` section is always framed by banners (above,
separating it from attributes or the file top; and below, before imports).

## Imports (S2)

Grouped, with a blank line between groups (so `rustfmt`'s
`group_imports = "Preserve"` keeps our order):

- **(a)** external-crate imports that fit on one line, together.
- **(b)** external-crate imports that span multiple lines, each padded with a
  blank line above and below.
- **(c)** `crate::` imports (single- or multi-line).

When the item list from one module gets long (rustfmt wraps it onto several lines), import
the module's items with a glob instead: `crate::screen::{Confirm, Input, …}` →
`crate::screen::*` (nested paths stay explicit next to it: `ui::{format::gb, *}`). Short lists
stay explicit.

All local imports use the `crate::` prefix — never bare `mod`-relative paths
(`use gamma::Foo` → `use crate::gamma::Foo`). With `imports_granularity =
"Crate"`, `rustfmt` merges same-crate imports into one statement, so the
`crate::` group renders multi-line once there are enough of them.

Import one module deep, not two: a module's items are re-exported from its `mod.rs`
(`pub(crate) use self::bar::Thing;`) and imported as `crate::foo::Thing` — never
`crate::foo::bar::Thing`. What only a module's own files share can stay unexported, and a module that
is a namespace (`token::GOTO`, `code::COMMA`) stays a `pub mod`.

```rust
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

use tokio::{
    io::unix::AsyncFd,
    sync::{mpsc, oneshot},
};

use crate::{
    gamma::GammaCtl,
    ipc::{Request, Response},
    ramp::Settings,
};
```

## Type groups (S8)

`struct`, `enum`, and `union` are all treated the same way. Each type is a
*group*, laid out as:

- **(a)** the type definition (`struct Foo` / `enum Foo` / `union Foo`)
- **(b)** inherent impls (`impl Foo`)
- **(c)** trait impls (`impl SomeTrait for Foo`)

Within a group these are separated by blank lines only; banners separate one
group from the next. Trait definitions (S7) follow the same per-item banner
separation.

```rust
/**************************************************************************************************/

struct Foo { /* ... */ }

impl Foo { /* ... */ }

impl SomeTrait for Foo { /* ... */ }

/**************************************************************************************************/

struct Bar { /* ... */ }
```

### Impls away from their type

A file may hold a lone `impl Foo` for a type defined elsewhere in the crate — this is how a large
type is split by *concern*, one file per concern (`Machine`), each owning the methods and the private
helpers they need. Such a block is a type group like any other.

### Splitting large impl sets

When a type has many impls, break them into banner-separated semantic groups —
banners may appear *within* a type's group for this.

- **Many trait impls** — cluster related traits, one banner per cluster. Common
  clusters:
  - `Clone`, `Default`
  - `From`, `Into`
  - `Debug`, `Display`
  - `Eq`, `Hash`, `PartialEq`
  - `AsRef`, `Deref`, `DerefMut`
  - `Deserialize`, `Serialize`
- **Many inherent methods** — split `impl Foo` into several `impl Foo` blocks,
  each a semantic group (e.g. constructors, accessors, conversions), separated
  by banners. A short comment above a block can name the group.

Reach for this only when the impl set is large enough that clustering aids
navigation; a type with a couple of impls keeps them under one banner with
blank-line separation.

### Enum variants

Sort variants alphabetically, with two exceptions:

- **Established order** — keep a conventional sequence when one exists (e.g.
  `Ok` before `Err`, or `Less` / `Equal` / `Greater`).
- **`Default`** — when the enum implements `Default`, the default variant may
  lead; the rest are sorted after it.

Separate multi-line variants (a struct/tuple variant whose body spans lines)
from their neighbours with a blank line. Single-line variants may sit together.

```rust
enum Request {
    Get {
        output: Option<String>,
    },

    List,

    Set {
        output: Option<String>,
        brightness: Option<Adjust>,
    },
}
```

### Struct fields

Separate multi-line fields with a blank line; single-line fields with nothing
above them may sit together. A field counts as multi-line if it spans more than
one line *including* any doc comment or attribute above it — so a documented or
attributed field is always set off from its neighbours. (Enum struct-variant
fields follow the same rule.)

```rust
struct Gamma {
    control: ZwlrGammaControlV1,
    output_idx: usize,

    /// LUT size from the GammaSize event; `None` until it arrives.
    size: Option<u32>,

    failed: bool,
}
```

## Ordering

Within a section, order items by:

1. **Visibility** — `pub`, then `pub(crate)`, then private.
2. **Alphabetical** — within the same visibility.

Inside an `impl` block, **constructors always come first** (e.g. `new`, `bind`),
before the visibility/alphabetical ordering of the remaining methods.

**Exception — sequential flow.** Alphabetical order may be broken when items
form a clear sequence: keep them in call/execution order instead. This applies
when they're always used in a fixed order (e.g. `init` → `process` → `output`),
or when each calls the next in a chain (`foo` calls `bar` calls `baz`). Reading
the pipeline top-to-bottom wins over alphabetizing it. Use this deliberately for
a genuine sequence — not as a general escape hatch from alphabetical order.

## Function bodies

Blank lines carry the structure inside a function:

- **Nested items** — a `use`, `const`, `fn`, etc. declared inside a function
  follows the same section order as file scope (S0–S11), but the sections are
  separated by a blank line rather than a banner, and the item block is
  blank-line-separated from the statements below it.
- **Multi-line statements** — any statement whose source spans more than one
  line (a wrapped expression, or an `if`/`for`/`match`/`loop` block) is set off
  from its neighbours with a blank line. Consecutive one-liners may sit together.
- **Multi-line match arms** — an arm whose body spans more than one line is
  separated from adjacent arms by a blank line.
- **No `?` inside call arguments** — `m.mem.set(var, m.expr()?)?` hides an early exit
  mid-expression; bind it first: `let value = m.expr()?;`. Wrapping a result in `Ok` or `Some` is fine.
- **A call rustfmt splits over lines** — rebind its parts with `let` so it fits on one, above all a
  `format!` / `writeln!`, whose string can then name them inline.

## Names and parameters

- **A name says what a call does**: into a sink (a writer, a channel) `write_`, `send_`, `push_`,
  `draw_`; building a value `new_` / `make_`, or the noun of what it returns.
- Context (`&self`, `m: &mut Machine`, `p: &mut Picture`), then inputs, then outputs: an out-param
  (`out: &mut String`) is last.

## Idioms

- Nightly features are welcome.
- **`try` blocks over chains** of two or more `.and_then` / `.filter`, with the type annotated:
  `let result: Result<()> = try { … };`. A single `.and_then` is fine.
- **Text is written into the caller's buffer**: `write_*` fns that take `out: &mut String`, and
  `let _ = writeln!(out, …)`, not `out.push_str(&format!(…))`.

## Comments

Only what is not obvious: a trap, an invariant invisible locally, why the obvious way fails, what the
real machine does. Never restate the code.

## Nesting

Prefer early returns to deep nesting. When a `match`/`if` guards a large happy
path, dispatch the error/empty cases first (with `?` / `return` / `bail!`) and
let the main body continue at the outer indentation level, rather than wrapping
it inside an arm or block. Bind what you need out of the `match` instead of
nesting the rest of the function in its `Ok` arm.

The exception: when only a statement or a few lines follow the guard, nest them
(`if let Some(foo) = bar() { baz(); }`), since the early return would save nothing.

```rust
// Handle the error case in the match, keep the body flat below it:
let outputs = match send_request(&req)? {
    Response::Ok { outputs } => outputs,
    Response::Error { message } => bail!("{message}"),
};

for o in outputs {
    // ... top level, not indented under a match arm
}

Ok(())
```

## Cargo.toml

- Dependencies sorted alphabetically.
- Each dependency's `features` list sorted alphabetically.

## rustfmt

Formatting is governed by `rustfmt.toml`. Key settings the conventions above
rely on:

- `group_imports = "Preserve"` — keeps the import grouping we author.
- `imports_granularity = "Crate"` — merges same-crate imports.

Banners are ordinary block comments within the 100-column `max_width`, so
`rustfmt` leaves them untouched.
