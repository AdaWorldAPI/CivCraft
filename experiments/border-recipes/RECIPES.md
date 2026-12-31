# The 34 recipes: intended operation against what the kernel computes

Compared: `recipes.rs` (intent), `recipe_kernels.rs` (`apply()`) and `recipe_dispatch.rs` in
`lance-graph-contract`, revision 2888180ed177, plus other implementations found by search and read.
Nothing was built or run. `maturity = Operational` only promises that a kernel has some effect
(writes a field or moves confidence), not that it does what its name says.

Classes:
- **performs**: computes the intended operation on its inputs, even if simply.
- **approximates**: a scalar proxy that responds to the right quantity in the right direction.
- **structural**: only transforms, reorders or re-reads data; the intended judgement is not made.
- **demonstration**: ignores its input.

NARS = the kernel calls a truth function. No kernel does: the file imports only `recipes`.
Paths: `P` = lance-graph-planner/src, `C` = lance-graph-contract/src, `N` = ndarray/src/hpc/styles,
`G` = lance-graph-cognitive/src/spo/gestalt.rs. † = that implementation uses NARS truth revision or inference.

| id | name | intended | kernel computes | class | NARS | richer elsewhere |
|---|---|---|---|---|---|---|
| 1 | Recursive Thought Expansion | deepen recursively until a noise-floor stop | halves free energy to a floor, adds steps to rung | approximates | no | N/rte.rs:32 |
| 2 | Hierarchical Thought Decomposition | split a task into a hierarchy | reorders scores: at-or-above mean first | structural | no | N/htd.rs:20 |
| 3 | Structured Multi-Agent Debate | agents debate, NARS-revised vote | score spread under 0.3 raises confidence, else lowers | approximates | no | N/smad.rs:23 †, C/escalation.rs:144 |
| 4 | Reverse Causality Reasoning | infer backward from effect to cause | reverses the candidate list | structural | no | P/nars/tactics.rs:177 † |
| 5 | Thought Chain Pruning | prune weak branches | drops scores below mean × (1 − sd) | performs | no | N/tcp.rs:21 (novelty rule) |
| 6 | Thought Randomization | perturb above the noise floor | alternating ± temperature-scaled offset, deterministic | performs | no | - |
| 7 | Adversarial Self-Critique | challenge a belief with its negation | confidence over 0.6: +0.05, else −0.15 | structural | no | P/nars/tactics.rs:479 † |
| 8 | Conditional Abstraction Scaling | scale abstraction level by condition | rounds scores to a grid chosen by rung | approximates | no | P/nars/tactics.rs:359 † |
| 9 | Iterative Roleplay Synthesis | iterate personas and synthesize | multiplies all scores by 0.5 + temperature | structural | no | N/irs.rs:15 |
| 10 | Meta-Cognition Prompting | monitor and correct own calibration | confidence >0.7 and surprise >0.5: −0.2 | approximates | no | N/mcp.rs:50, P/mul/compass.rs:148 |
| 11 | Contradiction Resolution | detect opposing truths, preserve the contradiction | same topic, frequency gap >0.5: −0.2 | performs | no | P/nars/belief.rs:191 † |
| 12 | Temporal Context Augmentation | add temporal precedence (Granger lane) | rotates the candidate list by one | structural | no | G:892, N/tca.rs:22 |
| 13 | Convergent & Divergent Thinking | switch explore and exploit by temperature | hot: index-scaled offsets, wrapped; cold: keep maximum | performs | no | N/cdt.rs:6 |
| 14 | Multimodal Chain-of-Thought | bind several modalities into one fingerprint | replaces all scores with their mean | structural | no | N/mct.rs:14 |
| 15 | Latent Space Introspection | read the distribution of clusters | writes standard deviation of scores into sd | performs | no | N/lsi.rs:15 |
| 16 | Prompt Scaffold Optimization | optimize the reasoning scaffold | sorts scores descending | structural | no | N/pso.rs:28 |
| 17 | Cognitive Dissonance Induction | oppose a held belief to force inquiry | appends fixed belief (0.1, 0.6), dissonance +0.3 | structural | no | N/cdi.rs:7 |
| 18 | Context Window Simulation | keep state in persistent memory | copies the top score into beliefs | structural | no | N/cws.rs:10 |
| 19 | Algorithmic Reverse Engineering | recover a component by inverse | XORs two constants | demonstration | no | N/are.rs:13 |
| 20 | Thought Cascade Filtering | run strategies, select by agreement | keeps the median score, confidence +0.05 | approximates | no | - |
| 21 | Self-Skepticism Reinforcement | challenge beliefs more under uncertainty | −0.1 × max(0, confidence − free energy) | approximates | no | G:941, N/ssr.rs:19 |
| 22 | Emergent Task Decomposition | let data clusters define subtasks | splits at largest gap, keeps upper group | performs | no | N/etd.rs:11 |
| 23 | Adaptive Meta-Prompting | learn which style works (TD) | surprise over 0.5 raises rung by one | approximates | no | N/amp.rs:18, G:793 |
| 24 | Zero-Shot Concept Fusion | bind two concepts, recoverably | XORs two constants | demonstration | no | N/zcf.rs:13 |
| 25 | Hyperdimensional Pattern Matching | find the pattern nearest a query | keeps score nearest the constant 0.5 | structural | no | - |
| 26 | Cascading Uncertainty Reduction | prune coarse to fine | repeatedly drops below-mean scores, confidence +0.1 | performs | no | - |
| 27 | Multi-Perspective Compression | compress perspectives to consensus | replaces scores with their mean | approximates | no | N/mpc.rs:6 |
| 28 | Self-Supervised Analogical Mapping | map relation A→B onto C | 0.1 × ((1 − sd) − 0.5) | structural | no | N/ssam.rs:12 |
| 29 | Intent-Driven Reframing | reframe by detected intent | keeps the maximum score | structural | no | N/idr.rs:15 |
| 30 | Shadow Parallel Processing | verify by independent paths agreeing | mean against midrange of the same scores | approximates | no | - |
| 31 | Iterative Counterfactual Reasoning | build and compare counterfactual worlds | −0.15 × \|1 − 2·surprise\| × confidence | structural | no | P/chain_counterfactual.rs:220 †, P/pearl.rs:322 |
| 32 | Semantic Distortion Detection | detect meaning drift against noise floor | charges distance of score mean from 0.5 | structural | no | N/sdd.rs:13 |
| 33 | Dynamic Task Meta-Framing | switch frame when blocked | if sd says BLOCK, temperature +0.3 | approximates | no | N/dtmf.rs:12 |
| 34 | Hyperdimensional Knowledge Fusion | fuse across domains, auditably | XORs three constants | demonstration | no | N/hkf.rs:15 |

Counts: performs 7, approximates 10, structural 14, demonstration 3.

Least certain: 3, 8, 20, 30 (weak proxies), 7, 28, 32 (read a quantity unrelated to the judgement, so not counted as
proxies), 17, 18, 25. In 21, free energy (surprise) stands in for evidence, so high surprise lowers skepticism.
`N/` has no file for 4, 6, 7, 8 or 11; `tr_diverge` (P/nars/tactics.rs:274 †) is analogy, not randomization.
`fuse` (C/fusion.rs:199) fuses by independent evidence roots; unclear if it is meant as recipe 34. `G` is in a crate
outside the workspace; unclear whether it builds. `C/recipe_substrate.rs` fills `ThoughtCtx` from real tenants, but
candidates there are offsets of witness edges to the quorum edge, so reversing or rotating them carries no causal or time order.

## Repair order for the border question

- **12 first.** Needs timestamped events with identity (who did what, when observed); `ThoughtCtx` has no time. `G:892`
  is a 60% heuristic on one confidence trajectory, not a Granger test; `P/temporal.rs:370` orders rows by version, not cause.
- **11 next.** Needs a statement per claim and evidence bases, so repeated evidence is not counted twice; back it with
  `BeliefArena` (P/nars/belief.rs:191). Today the projection yields one belief, so no conflict exists there; in
  `run_ladder`, 17 (rung 4) injects frequency 0.1 before 11 (rung 6), which then reports it if the real frequency exceeds 0.6.
- **4.** Needs cause and effect pairs with event identity and order. `rcr_abduce` gives weak hypotheses from a shared
  predicate and uses no time, so its direction is not causal evidence.
- **31.** Needs a recorded causal chain and a named step to cut. `counterfactual_replay` (P/chain_counterfactual.rs:220)
  replays with it removed; `P/pearl.rs` notes that one-at-a-time removal is not a full causal test.
- **10.** Needs past forecasts paired with outcomes per rival. `brier_score` (P/mul/compass.rs:148) scores such pairs;
  `ThoughtCtx` holds only one current confidence.
