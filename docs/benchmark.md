# Agent benchmark

The question this project is judged by: **does an agent convert LaTeX to Typst better or
more cheaply with ByeTex than without it?** `scripts/bench.py` measures it directly.
The same agent gets the same paper and the same task in each *arm*; the only difference is
whether ByeTex is available.

| Arm | The agent has |
|---|---|
| `alone` | `typst`, the LaTeX source, the reference PDF |
| `v074` | the same, plus the frozen pre-refactor `byetex` binary and one sentence pointing at its getting-started skill |

There is no `v0.7.4` tag. The frozen baseline is commit `a22fef1`; every run's `meta.json`
records the binary's version and SHA-256.

## Running it

```bash
RUN="uv run --with requests --with Pillow --with pymupdf python scripts/bench.py"
$RUN probe  --byetex target/release/byetex --model haiku     # isolation self-test, cents
$RUN run    --paper 2605.22549 --arm alone --model sonnet    # one real conversion
$RUN score  ../bench-runs/<run>                              # re-score, no model call
$RUN report                                                  # table + arm comparison
```

`run` spends real money; `--max-usd` caps each run. Runs go to `<workspace>/bench-runs/`,
outside every checkout, and are never overwritten. Papers need a corpus payload and a cached
`tests/visual/<id>/truth.pdf` in the primary checkout.

## Decision rule

Quality first, then cost. An arm **wins** only if every quality metric is within 0.01 of
`alone` *and* it costs at least 40% less. Verdicts: `win`, `too-small`, `quality-drop`,
`no-data`. There is deliberately no composite score (see `docs/scorecard.md` for what one hid).

| Quality metric | What it catches |
|---|---|
| `compiled` | `out/main.typ` does not build |
| `word_recall` | lost prose: multiset of 5+ letter words in the reference PDF that also occur in the `.tex` |
| `word_precision` | invented or duplicated prose |
| `table_number_recall` | a decimal in a table cell that was dropped or altered |
| `cite_recall` | cited keys missing from the Typst |
| `figure_recall` | included graphics never referenced |
| `heading_recall` | lost sections |
| `math_recall` | an equation that is missing or shows different maths |
| `algorithm_recall` | algorithm captions, steps, `if`/`for` keywords and comments that are lost or run together |

**How equations are compared** (`scripts/bench_math.py`). Source text cannot be compared, so
both sides are rendered one equation per page: LaTeX under the paper's own preamble, Typst from
`query(math.equation)` on the finished document, after helpers and templates have run. Then the
glyphs are compared: which symbols, at which script size, above or below the baseline, in what
order. Merging, splitting, moving or line-breaking equations passes. `result.json` lists every
failure with its LaTeX.

Along the way: cost, tokens, turns, failed `typst compile`s, error lines seen, bytes typed.
`total_cost_usd` is a list-price estimate made by the CLI, not a bill.

Calibration on `2605.22549` (688 equations, 2 algorithms):

| Output | `word_recall` | `math_recall` | `algorithm_recall` |
|---|---|---|---|
| the four pilot agents | 0.997–0.998 | 0.999–1.000 | 1.000 |
| raw v0.7.4, untouched | 0.990 | 0.916 | 0.600 |

So the raw converter output nearly passes on words and clearly fails on equations and
algorithms. Damaging a good output on purpose is caught too: swapped `φ`/`ϕ` 0.983, `^2`
turned into `_2` 0.943, a dropped factor 0.975, `∑` turned into `∏` 0.949.

Raw v0.7.4 on ten papers (nine picked at random), before and after three converter fixes the
metric led to (Greek variants, deleted arguments, accidental calls and fractions):

| Paper | Equations | v0.7.4 | With fixes |
|---|---|---|---|
| 2605.22159 | 877 | 0.719 | 0.747 |
| 2605.22549 | 688 | 0.916 | 0.985 |
| 2605.22736 | 1406 | 0.850 | 0.925 |
| 2605.22817 | 303 | 0.957 | 0.987 |
| 2605.22821 | 231 | 0.965 | 0.965 |
| 2605.31011 | 585 | 0.990 | 0.997 |
| 2605.31072 | 1306 | 0.933 | 0.995 |
| 2605.31345 | 1812 | 0.918 | 0.985 |
| 2605.31394 | 217 | 0.912 | 0.912 |
| 2605.31579 | 832 | 0.673 | 0.752 |

## Isolation

Each agent runs with `--safe-mode` (no CLAUDE.md, skills, plugins or memory), a clean PATH,
and an OS sandbox that blocks the network and hides this repo. `probe` verifies all of it with
a live agent; run it after a Claude Code upgrade.

One gap: the sandbox cannot stop a binary being *executed* by absolute path, so an old
`~/.local/bin/byetex` is reachable by an agent that guesses it. Any ByeTex use in the `alone`
arm marks the run invalid, and invalid runs are excluded from comparisons.

## What it does not measure

- **Some equation details.** Lost `\mathbb`/`\mathbf` (alphabets fold to plain letters),
  delimiters, punctuation, primes, dots, accents, equation numbers.
- **`a/b` set as a stacked fraction.** Usually the same maths, but `1/2n` can regroup and the
  glyphs alone cannot tell. Counted in `math_slash_restyled`, not as wrong: raw v0.7.4 has 54.
- **Equations LaTeX cannot typeset on their own**, counted in `math_untestable`. Usually none,
  but 88 of 319 in `2605.22821`; check the count before trusting a score.
- **Which equations LaTeX prints.** Those inside drawings and in `\if` branches that are not
  taken are counted too, so a few "missing" ones may be right to be missing.
- **Algorithm nesting and line numbers**, and any package other than `algorithmic` /
  `algpseudocode`, which score `None`.
- **Looks.** By design, page layout is not scored. Typst readability is not scored either.
- **Variance.** One run per cell is an anecdote. Use at least two before drawing conclusions.

## Pilot, 2026-12-25

One paper (`2605.22549`), one run per cell, to test the harness. Not evidence either way.

| Run | Cost | Output tokens | Turns | Failed compiles |
|---|---|---|---|---|
| Opus, alone | $3.18 | 76.8k | 62 | 0 |
| Opus, v0.7.4 | $2.73 | 35.3k | 59 | 1 |
| Sonnet, alone | $1.22 | 41.8k | 36 | 1 |
| Sonnet, v0.7.4 | $1.28 | 34.6k | 68 | 2 |

All four are valid, compile, and tie on every quality metric, including the equation and
algorithm checks added afterwards. v0.7.4 saves 9% overall:
verdict `too-small`. It cuts typing, but both ByeTex agents still read the whole source more
than once, then wrote a script to repair the converter's output.
