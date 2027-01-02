#let paper(title: none, authors: (), abstract: none, keywords: (), body) = {
  set document(title: title, author: authors.map(a => a.name))
  set page(paper: "a4", margin: 2.2cm, numbering: "1")
  set text(font: "New Computer Modern", size: 10pt)
  set par(justify: true)
  set heading(numbering: "1.1")
  set math.equation(numbering: "(1)")
  show figure.where(kind: "theorem"): it => align(left, block[*#it.supplement #it.counter.display() (#it.caption.body).* #emph(it.body)])
  align(center)[
    #text(17pt, weight: "bold", title) \ #v(4pt)
    #grid(columns: authors.len(), gutter: 18pt, ..authors.map(a => [#a.name \ #text(8.5pt)[#a.affiliation \ #a.email]]))
  ]
  pad(x: 1.2cm)[*Abstract.* #abstract \ *Keywords:* #keywords.join(", ")]
  body
}
#let theorem(name, body) = figure(kind: "theorem", supplement: "Theorem", caption: name, body)
#let proof(body) = block[_Proof._ #body #h(1fr) $square$]
#let norm2(x) = $lr(||#x||)^2$
#let EE = $op("E", limits: #false)$
#let rate(k) = calc.round(1 / calc.sqrt(k), digits: 4)

#show: paper.with(
  title: [Averaged Gradient Methods with Noisy Curvature],
  authors: (
    (name: "Ada Lindqvist", affiliation: "Northfield Institute of Technology", email: "ada@example.org"),
    (name: "Ravi Menon", affiliation: "Department of Mathematics, Eastlake University", email: "ravi@example.org"),
    (name: "Chloé Dubois", affiliation: "Lakeside Research Laboratory", email: "chloe@example.org"),
  ),
  abstract: [We study averaged stochastic gradient methods in which both the gradient and the curvature are observed with noise. We show that a simple averaging rule attains the $O(1\/sqrt(K))$ rate without knowledge of the noise level, and we confirm the prediction on three synthetic problems.],
  keywords: ("stochastic optimization", "averaging", "convergence rates"),
)

= Introduction <intro>
Stochastic approximation goes back to Robbins and Monro @robbins and remains the workhorse of modern machine learning @vaswani @kingma. The classical theory @nesterov assumes that the step size is tuned to the noise, which is rarely possible in practice.#footnote[In our experience the noise level changes by an order of magnitude during a single run.]
This paper makes two contributions:
- a step-size rule that does *not* need the noise level, given in @step;
- a matching convergence guarantee, stated as @main.

@setup fixes notation, @analysis proves the result, and @experiments reports numerical evidence.

= Problem setup <setup>
Let $f: RR^d -> RR$ be convex and differentiable. We want to solve
$ min_(x in RR^d) f(x) = EE [F(x, xi)], $ <problem>
where $xi$ is a random variable. We assume the gradient is Lipschitz,
$ ||nabla f(x) - nabla f(y)|| <= L ||x - y|| quad "for all" x, y in RR^d, $ <lip>
and that the oracle $g_k$ is unbiased with bounded variance:
$ EE [g_k] &= nabla f(x_k), \ EE [norm2(#$g_k - nabla f(x_k)$)] &<= sigma^2. $ <noise>

== The averaged iteration <iteration>
Starting from $x_0$, the method computes
$ x_(k+1) = x_k - eta_k bold(H)_k^(-1) g_k, quad eta_k = eta_0 / sqrt(k + 1), $ <step>
and returns the average $macron(x)_K = 1/K sum_(k=1)^K x_k$. The curvature estimate is
$ bold(H)_k = mat(delim: "(", a_k, b_k; b_k, c_k) + lambda bold(I). $ <curv>
Steps that would increase the model are clipped according to
$ alpha_k = cases(1 & "if" norm2(#$g_k$) <= tau_n (x), tau / norm2(#$g_k$) & "otherwise".) $ <clip>

= Analysis <analysis>
#theorem[Convergence][Let @lip and @noise hold and let $D = ||x_0 - x^*||$. Then the average satisfies $EE [f(macron(x)_K)] - f(x^*) <= C \/ sqrt(K)$ for a constant $C$ depending only on $L$, $D$ and $sigma$.] <main>

#proof[Expanding the square in @step and taking expectations gives
$ EE norm2(#$x_(k+1) - x^*$) <= EE norm2(#$x_k - x^*$) - 2 eta_k EE [f(x_k) - f^*] + eta_k^2 sigma^2. $ <descent>
Summing @descent over $k$ and using convexity yields
$ EE [f(macron(x)_K)] - f^* <= (D^2 + sigma^2 sum_(k=1)^K eta_k^2) / (2 sum_(k=1)^K eta_k), $ <final>
which is the claim.]

The bound is tight up to constants, as the integral
$ integral_0^oo e^(-t^2) dif t = sqrt(pi) / 2 $ <gauss>
shows for Gaussian noise.

= Experiments <experiments>
@problems lists the test problems and @rates the rate predicted by @main. The measured curves in @curves follow the prediction closely.

#figure(
  table(columns: 4, align: (left, right, right, center),
    table.header[Problem][Dimension][Samples][Convex],
    [Least squares], [50], [10,000], [yes],
    [Logistic], [120], [25,000], [yes],
    [Matrix sensing], [400], [8,000], [no]),
  caption: [Synthetic test problems.],
) <problems>

#figure(
  table(columns: 3,
    [$K$], [$1 \/ sqrt(K)$], [$K^2$],
    ..for k in range(1, 6) { ([#(k * 100)], [#rate(k * 100)], [#calc.pow(k * 100, 2)]) }),
  caption: [Predicted rate, computed when the paper is compiled.],
) <rates>

#figure(image("curve.pdf", width: 80%), caption: [Suboptimality against iteration for three noise levels $sigma in {0.1, 0.5, 1}$.]) <curves>

Averaging helps most when the noise is large. Over the #range(5).len() horizons tested, the slowest predicted rate is #rate(100) and the fastest #rate(500).

= Conclusion
We gave a parameter-free averaging rule with a guarantee that matches the best known rate. Extending @main to non-convex problems is left for future work.

#bibliography("refs.bib")
