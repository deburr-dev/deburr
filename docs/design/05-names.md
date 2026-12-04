# 05 · Names

> **Decided 2026-12-04 (D1): `deburr`.** Organisation `github.com/deburr-dev` (exists), repository
> `deburr-dev/deburr`. **No `.dev` domain**: the website is GitHub Pages at
> `deburr-dev.github.io`. Section 6's "before committing" list is superseded: the organisation
> exists; crates are not published before 1.0 (so no crate-name reservation yet); a domain is not
> wanted. The comparison below is kept as the record of why.

## 1. What a good name looks like here

The owner's projects are named with short, uncommon, real craft words, usually something you do
to a material: **tauten**, **strop**, **weft**, **splicery**, **writfold**, **gripsack**. The
GitHub organisation is `<name>-dev`, the repository `<name>-dev/<name>`, the site
`<name>-dev.github.io` behind `<name>.dev`.

So: one word, 5–9 letters, typeable as a command, evocative of *removing small defects* or
*checking fit*, not containing "grip" (the project is not a gripsack component), and free on
crates.io with a free `<name>-dev` organisation.

## 2. How availability was checked (2026-12-04)

- crates.io: `GET /api/v1/crates/<name>` (404 = free).
- GitHub: `gh api users/<name>` and `users/<name>-dev`; `search/repositories?q=<name> in:name`.
- PyPI and npm: registry lookups (relevant only if wrappers or an editor extension are published).
- `.dev` domain: a DNS NS query. `NXDOMAIN` means not delegated, which usually means
  unregistered. **Not a registrar check: confirm before relying on it.**
- Not checked: trademarks, Homebrew/apt package names, existing binaries of the same name on
  common distributions.

## 3. Candidates

| # | Name | Meaning | crates.io | `<name>-dev` org | `<name>` on GitHub | PyPI / npm | `<name>.dev` | Notes |
|---|---|---|---|---|---|---|---|---|
| 1 | **deburr** | To remove burrs: the small sharp ridges left on a part after it is cut | free | free | org exists, 0 public repos | free / **taken** (a 0.0.3 string utility) | NXDOMAIN | Lodash has a well-known `_.deburr` (strips diacritics), so JavaScript search results are noisy. Small repos: `gitRaiku/deburr` (a status bar, 13 stars) |
| 2 | **linish** | Linishing: finishing a surface on an abrasive belt to remove burrs and marks (British workshop term). Reads as *lint* + *finish* | free | free | user, 2 repos | free / free | NXDOMAIN | Cleanest namespace of all candidates. Less widely known word |
| 3 | **finecomb** | To go through something with a fine-tooth comb | free | free | user exists | free / free | NXDOMAIN | Plainest meaning. Two small unrelated repos (7 stars) |
| 4 | **burler** | In weaving, the person who inspects finished cloth and removes burls, knots and loose threads | free | free | user, 0 repos | **taken** / free | NXDOMAIN | Closest literal match to "lint", in the same textile family as *weft*. Sounds like "burglar" when spoken |
| 5 | **punctilio** | A fine point of exactness; from *punto*, a point or dot | free | free | org, 0 repos | free / **taken** | NXDOMAIN | The dot pun is good; nine letters; an existing 14-star repo of the same name |
| 6 | **toothcomb** | As finecomb | free | free | free | free / free | NXDOMAIN | `codebox/toothcomb` (14 stars) exists |
| 7 | **lintwright** | A maker of lint checks | free | free | free | free / free | NXDOMAIN | Self-explanatory, but "-wright" names are common and it says nothing about dotfiles or defects |
| 8 | **dotgauge** | A gauge for dotfiles (go/no-go gauge) | free | free | free | free / free | NXDOMAIN | Most descriptive; least like the family; ties the name to "dotfiles" if scope widens |

Considered and rejected because the name is taken by something close enough to confuse:

| Name | crates.io holder |
|---|---|
| `lintel` | "Validate JSON and YAML files against JSON Schema": a direct neighbour |
| `tittle` | "Dotfile manager" |
| `fettle` | A Claude Code file-tools utility (2026) |
| `trammel` | "Config-driven architectural conformance tool for Rust workspaces" |
| `plumbline`, `preen`, `strigil`, `burnish`, `whet`, `perch`, `selvedge`, `heddle`, `teasel`, `stipple`, `noil`, `burl`, `swarf`, `scour`, `sift`, `frisk`, `riddle`, `garble`, `arris`, `ravel` | all taken on crates.io |

Free but weaker: `scutch`, `burling`, `nitcomb`, `dotcomb`, `pumice`, `gogauge`, `darner`,
`burrless`, `snagless`, `rclint`, `dotlint`, `lintrc`.

## 4. Recommendation

**Top pick: `deburr`.**

- It is the exact metaphor. A burr is a small defect left behind by an edit; it is harmless until
  something catches on it later, somewhere else. That is a mistyped config key.
- It is a verb, like *tauten* and *strop*, so the command reads as an instruction:
  `deburr check ~/.config`.
- Six letters, one obvious spelling once seen, no existing Rust crate, organisation and domain
  apparently free.
- Derived names fall out cleanly: crates `deburr-*`, codes `DBR-K001`, config `deburr.toml`,
  organisation `deburr-dev`, site `deburr.dev`.

Costs: the npm name is taken and "deburr" in a JavaScript context means Lodash's function. This
matters only if an npm wrapper or VS Code extension must carry the bare name; `deburr-cli` or
`@deburr/…` would do.

**Runner-ups, in order:**

1. **`linish`**: choose it if a completely clean namespace (crates.io, PyPI, npm, GitHub, domain)
   matters more than a word people already know. It carries a quiet "lint + finish" reading.
2. **`finecomb`**: choose it if the name should explain itself to someone who has never worked
   metal.
3. **`burler`**: choose it to stay in the weaving family with *weft*; accept how it sounds aloud.

## 5. Brand, logo and website direction (for `deburr`)

- **Idea.** A finished part. Clean, measured, slightly industrial; nothing cute.
- **Mark.** A square outline with one corner chamfered and a small triangular chip beside it: the
  burr just removed. Works at 16 px as a square with a cut corner. A second reading for dotfile
  people: a full stop with a nick taken out. Light and dark variants, as tauten ships
  (`assets/brand/*-icon.svg`, `*-icon-dark.svg`).
- **Motif.** The diagnostic underline (`^^^^^^^^`). The product's whole promise is the exact
  span, so the underline is the recurring graphic: under the wordmark, as the section rule, in
  the favicon's lower edge.
- **Colour.** Cool steel neutrals for surfaces; one hot accent (filing-spark vermilion) reserved
  for the underline and for errors in examples. Follow the siblings' convention that a second,
  muted colour marks *planned* material, and offer System / Light / Dark themes.
- **Type.** Lowercase wordmark set in the same monospace as the terminal examples.
- **Voice.** The house voice: plain statements, what is proved versus tested versus not checked,
  no superlatives. Tagline candidates: "Take the burrs off your config." · "Config checked against
  the version you actually run." · "The typo, underlined."
- **Site.** Built as [04-project-process.md](04-project-process.md) §10 describes: static pages
  with no third-party requests. Above the fold: one real diagnostic, rendered as text, with the
  span underlined. Pages: Overview, Quickstart, **Tools** (generated: verified versions and
  evidence tier per tool), **Rules** (generated), Editors, CI, Assurance (what is proved, tested
  and assumed), install script.
- **For `linish`**, the same system works with an abrasive-belt mark: two rollers and a band, the
  band doubling as the underline.

## 6. Before committing to a name

1. Confirm the `.dev` domain at a registrar and register it with the organisation.
2. Create the `<name>-dev` organisation and reserve the crate names (`<name>`, `<name>-kernel`,
   `<name>-syntax`, `<name>-model`, `<name>-engine`, `<name>-lsp`, `<name>-cli`, `<name>-host`).
   The first publish of each crate needs the owner (tauten's rule).
3. A quick trademark search in software classes.
4. Check that no common distribution ships a binary of that name.

None of these was done: creating organisations, repositories or packages was out of scope.
