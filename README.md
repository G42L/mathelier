<img src="assets/logo.svg" width="96" alt="Mathelier icon">

# Mathelier

**A maths workshop in your pocket:** an open-source CAS graphing calculator for
Android, with geometry, data and Python. It works offline, without ads or an
account.

*Mathelier* comes from *math* and *atelier*, the French word for workshop.

Symbolic answers come from
[Giac](https://xcas.univ-grenoble-alpes.fr/en.html); documents, graphs and
analysis are written in Rust.

![Notes with a graph and a drawing, 3D graphs and Python](docs/images/overview.png)

These are real screens, drawn by the app's own tests.

## What it does

<table>
  <tr>
    <th width="33%">Calculate</th>
    <th width="33%">Graph</th>
    <th width="33%">Dark mode</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/calculator.png" width="250" alt="Calculator with its keypad"></td>
    <td align="center"><img src="docs/images/graphs.png" width="250" alt="Graphs with a slider and a trace point"></td>
    <td align="center"><img src="docs/images/dark.png" width="250" alt="Turning points in dark mode"></td>
  </tr>
  <tr>
    <th>Table</th>
    <th>Statistics</th>
    <th>Fitted curve</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/table.png" width="250" alt="Table with a named and a calculated column"></td>
    <td align="center"><img src="docs/images/statistics.png" width="250" alt="Histogram, box plot and statistics"></td>
    <td align="center"><img src="docs/images/fit.png" width="250" alt="Data points with a regression line"></td>
  </tr>
  <tr>
    <th>3D graphs</th>
    <th>Geometry</th>
    <th>Other curves</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/surfaces.png" width="250" alt="Two surfaces that cut each other"></td>
    <td align="center"><img src="docs/images/geometry.png" width="250" alt="A right angle in a semicircle, with measurements"></td>
    <td align="center"><img src="docs/images/curves.png" width="250" alt="Polar and parametric curves and shaded inequalities"></td>
  </tr>
  <tr>
    <th>Differential equations</th>
    <th>Distributions and tests</th>
    <th>Units</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/slopes.png" width="250" alt="A field of slopes with two solutions"></td>
    <td align="center"><img src="docs/images/chance.png" width="250" alt="The normal distribution with a shaded area"></td>
    <td align="center"><img src="docs/images/units.png" width="250" alt="Calculations with units, and their keys"></td>
  </tr>
  <tr>
    <th>Sequences</th>
    <th>Cobweb diagrams</th>
    <th>Matrices</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/sequences.png" width="250" alt="Two sequences as dots"></td>
    <td align="center"><img src="docs/images/cobweb.png" width="250" alt="A cobweb diagram that approaches its limit"></td>
    <td align="center"><img src="docs/images/matrices.png" width="250" alt="Results with matrices, and their keys"></td>
  </tr>
  <tr>
    <th>Equations step by step</th>
    <th>Derivatives step by step</th>
    <th>Integrals, here in French</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/steps-quadratic.png" width="250" alt="A quadratic equation solved with its discriminant"></td>
    <td align="center"><img src="docs/images/steps-derivative.png" width="250" alt="A derivative with the product rule and the chain rule"></td>
    <td align="center"><img src="docs/images/steps-french.png" width="250" alt="An integral by parts, explained in French"></td>
  </tr>
  <tr>
    <th>Systems of equations</th>
    <th>Piecewise functions</th>
    <th>Several documents</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/system.png" width="250" alt="Two equations behind a brace, ready to solve"></td>
    <td align="center"><img src="docs/images/piecewise-history.png" width="250" alt="A piecewise function and its derivative"></td>
    <td align="center"><img src="docs/images/documents.png" width="250" alt="A list of documents to open, rename, copy and delete"></td>
  </tr>
  <tr>
    <th>Complex numbers</th>
    <th>Trigonometric equations</th>
    <th>Determinants</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/complex.png" width="250" alt="Complex solutions and a number in polar form"></td>
    <td align="center"><img src="docs/images/steps-sine.png" width="250" alt="All solutions of an equation with a sine, step by step"></td>
    <td align="center"><img src="docs/images/steps-determinant.png" width="250" alt="A determinant expanded along a row"></td>
  </tr>
  <tr>
    <th>Transformations</th>
    <th>Path of a point</th>
    <th>Sliders that play</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/transformations.png" width="250" alt="A triangle, its reflection and its rotation"></td>
    <td align="center"><img src="docs/images/locus.png" width="250" alt="An ellipse drawn by a point while another moves on a circle"></td>
    <td align="center"><img src="docs/images/sliders-play.png" width="250" alt="A sine curve whose height a slider changes by itself"></td>
  </tr>
  <tr>
    <th>Notes</th>
    <th>Graphs and drawings in notes</th>
    <th>A shared page</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/notes-steps.png" width="250" alt="Text, formulas and the steps of an equation on a page"></td>
    <td align="center"><img src="docs/images/notes-pictures.png" width="250" alt="A graph and a triangle between the texts of a page"></td>
    <td align="center"><img src="docs/images/sheet-pictures.png" width="250" alt="A page with a graph and a triangle on white paper"></td>
  </tr>
  <tr>
    <th>Columns side by side</th>
    <th>Values with counts</th>
    <th>Two loans</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/violins.png" width="250" alt="Two columns as violins and one as a box plot on the same scale"></td>
    <td align="center"><img src="docs/images/counted.png" width="250" alt="Statistics of marks, with the number of pupils from another column"></td>
    <td align="center"><img src="docs/images/two-loans.png" width="250" alt="Two loans with their payments, interest and balances"></td>
  </tr>
  <tr>
    <th>A wave fitted to data</th>
    <th>Predictions and residuals</th>
    <th>Bars of any width</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/sine-fit.png" width="250" alt="Monthly temperatures with a sine curve through them"></td>
    <td align="center"><img src="docs/images/residuals.png" width="250" alt="A prediction from the curve, and how far each point lies from it"></td>
    <td align="center"><img src="docs/images/bar-width.png" width="250" alt="A histogram with bars of width 5"></td>
  </tr>
  <tr>
    <th>Loans and savings</th>
    <th>Every payment</th>
    <th>Cash flows</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/loan.png" width="250" alt="A loan with its payment, interest and balance"></td>
    <td align="center"><img src="docs/images/payments.png" width="250" alt="A table with the interest and balance of every payment"></td>
    <td align="center"><img src="docs/images/cash-flows.png" width="250" alt="The present value and internal rate of return of a column"></td>
  </tr>
  <tr>
    <th>Python</th>
    <th>Mistakes in scripts</th>
    <th>Settings</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/python.png" width="250" alt="A Python script with printed lines and a curve"></td>
    <td align="center"><img src="docs/images/python-error.png" width="250" alt="An error message and the marked line"></td>
    <td align="center"><img src="docs/images/settings.png" width="250" alt="Angles, colours and files"></td>
  </tr>
</table>

On a tablet or a phone on its side, the keypad and the lists go beside the work:

![A phone on its side with a formula beside the keypad, and a tablet with graphs beside their list](docs/images/wide.png)

- **Textbook formulas:** fractions, roots, powers, integrals, sums, limits and
  matrices, typed on a maths keypad and shown the same way in results. Touch a
  formula to move the cursor. Tap a result to use it, hold it to copy it.
  Hold the entry field to paste.
- **Systems and piecewise functions** have keys of their own on the page `f(x)`.
  Add equations or cases while typing. An empty last condition means "otherwise",
  and conditions can be written as `0≤x<1`.
- **Matrices** of up to 20 by 20: pick a size, then add or remove rows and columns
  while typing. Determinants, inverses, reduced row echelon form, eigenvalues and
  more have keys. Sizes that don't fit together give a clear message.
- **Eight languages:** English, French, Swedish, German, Spanish, Italian,
  Portuguese and Dutch. The app follows the phone, or what you choose in the
  settings.
- **A real keyboard** works in formulas: `/` starts a fraction, `^` a power and
  `(` brackets, the arrows move, the space bar leaves a fraction or power, and
  Enter calculates. Ctrl+Z, C, X and V work too. In the table, arrows, Tab and
  Enter go to other cells. The wheel of a mouse zooms graphs.
- **Your colours:** light, dark or like the system, with one of eight accent
  colours or any other from a colour wheel or by its hex code. Texts stay readable
  with all of them.
- **Foldables:** open or close the phone at any time. What is typed, open or
  scrolled stays as it is.
- **Text mode** for typing Xcas syntax with the system keyboard.
- **Exact results** with a decimal value where there is one.
- **A warning** when an integral crosses a pole and so has no value, such as
  `integrate(1/x,x,-1,1)`.
- **Step by step**, as on paper: linear and quadratic equations and inequalities,
  systems with two or three unknowns, limits, integrals, and derivatives up to
  the third. Also factoring, the simple equations with sin, cos and tan (with
  all their solutions), determinants, inverses and row reduction. Touch the stairs next to `solve(x^2-5x+6=0,x)`, `solve(2x+3>7,x)`,
  `solve([x+y=3,x-y=1],[x,y])`, `limit(sin(x)/x,x,0)`, `diff(x^2*sin(x),x,2)` or
  `integrate(x*e^x,x)`. Giac checks every line first; if one doesn't hold, no
  steps are shown.
- **Variables and functions:** `a:=2`, `f(x):=a*sin(x)`. Tap one to edit it.
- **Units and constants:** `5_km/(20_min)` is exactly 25/6 m/s, and
  `72_km/_h -> _m/_s` converts. Metric and imperial units with prefixes,
  °C and °F, and constants such as `_c_` and `_h_`. Units that don't go together
  are refused.
- **Live results:** mark a calculation *Live* and it follows its variables.
- **Graphs** of anything in `x`, including calculus such as `diff(f(x),x)`.
  Tap a formula in the list to correct it, hold it to copy it.
  Drag to move and pinch to zoom, or double-tap to zoom in. With one finger: tap,
  then touch again and slide down to zoom in or up to zoom out. Tap a curve to
  trace it.
- **Other curves:** parametric `(cos(t), sin(2t))`, polar `r = 4cos(3t)`,
  equations such as `x^2+y^2=9`, and inequalities such as `y<x^2 and x>0` with
  their region shaded. Pick the kind above the keypad; the range of `t` is below
  the formula.
- **Differential equations** such as `y' = x-y`: the field of slopes, with
  solutions through the points you tap. Drag a point and its solution follows.
  *Solve exactly* asks Giac for the formula, and `desolve` also takes equations
  of higher order.
- **Sequences**, directly as `2n+1` or by recurrence as `u(n+1) = u(n)/2+3`, also
  with two earlier terms. See them as dots, as a table or as a cobweb diagram.
  *Exact formula* asks Giac for `u(n)` without the earlier terms.
- **3D graphs** of `z = f(x, y)`. Drag to turn, use two fingers to move and
  zoom, or zoom with one finger as above. Tap a surface to read a point. The
  height adjusts to the surfaces.
- **Geometry:** points, segments, lines, circles and polygons, midpoints,
  perpendiculars, parallels, perpendicular bisectors and crossings. Drag a point
  and everything built on it follows, with live lengths, areas and angles. Drag a
  label if it is in the way. Tap a measurement to give it a name, and the
  calculator, graphs and scripts can use it: it follows the drawing,
  and so do results marked *Live*.
- **Transformations:** reflect, rotate, translate or scale a shape. Its image
  follows when you drag the original. Tap an image with *Move* to change the
  angle or factor, which may be an expression such as `360/5`.
- **Paths:** the curve that one point draws while another moves along a line or
  a circle, such as a parabola or an ellipse. It follows the drawing too.
- **Sliders** for the variables a graph uses, with a play button that moves them
  by itself.
- **Zeros, minimums, maximums and intersections** of what's on screen, plus
  *Solve exactly* to hand an equation to Giac.
- **Area** under a curve or between two, shaded, with ends to drag, and the
  **tangent** at the point you trace. A **table of values** shows all functions
  side by side.
- **Share** a graph, or a calculation with its steps, as a picture or a PDF.
- **Notes:** a page of text and formulas in every document, to write down how a
  problem is solved. Results follow the variables, also those from a slider or a
  drawing, and what a note defines works in graphs and calculations. Add a copy
  of your graph or your drawing: the graph follows the variables as well, and
  both can be opened again to change them. A shaded area or a tangent comes
  along. Send any line of the calculator to the page with one tap, and unfold
  the steps of a result there. Share the page as a picture or a PDF.
- **Table** with cell formulas (`=mean(A1:A9)`) and column formulas (`A^2`).
  Paste from a spreadsheet, or copy the table back out. A named column is a
  list in the calculator: `mean(weight)`.
- **Statistics:** histogram, box plot, quartiles and deviations. A second column
  can say how often each value occurs. Several columns appear side by side on
  one scale, as box plots or, from 20 values, as violins. Choose how wide the
  bars of the histogram are.
- **Distributions:** normal, t, χ², F, binomial, Poisson, geometric and
  exponential, with the area shaded. Find the probability of an interval, or the
  interval with a probability.
- **Hypothesis tests** with confidence intervals: means, pairs, proportions,
  independence, goodness of fit and correlation, from the table or from a
  summary.
- **Regressions:** linear, quadratic, cubic, exponential, logarithmic, power, sine
  and logistic, with R². Predict y from x or x from y, and see in the residuals
  whether the curve suits the data. On the graph, the curve follows the table.
- **Checked twice:** definite integrals are also calculated numerically, and a
  warning appears if the two don't agree or if the integral has no value.
- **Finance:** loans and savings with any one number unknown, the balance as a
  graph and every payment in a table. Nominal and effective interest rates, and
  the present value and internal rate of return of a column of cash flows. See
  how much time and interest extra repayments save, or compare two loans.
- **Python:** write, run and stop scripts. They can ask questions with
  `input()`, import each other, and use modules such as `math`, `random`,
  `statistics`, `fractions` and `decimal`. Afterwards, type lines at `>>>` to
  look into their variables. `from mathelier import *` adds:

  | | |
  |---|---|
  | `get("a")` | a variable, or a column of the table by name or letter, as a list |
  | `get("f")` | a function of the calculator: `f = get("f")`, then `f(2)` |
  | `put("a", 5)` | stores a number or a list of numbers in the calculator |
  | `plot(y)`, `plot(x, y)`, `scatter(x, y)` | a line through points, or points |
  | `graph(f, -5, 5)` | the curve of a function |
  | `show()` | finishes a picture and starts the next one |

- Hold an icon to see its name.
- **Complex numbers:** tap `ℝ` above the keypad, and equations and factors also
  have complex answers, shown as a+bi or as r·e^(iθ). The page `i` has keys for
  `re`, `im`, `conj`, `arg` and more. `csolve` and `cfactor` work at any time.
- **Numbers as you like them:** from 0 to 10 decimals, scientific or engineering
  notation, and the exact or the decimal form first. The app keeps calculating
  and copying with all digits.
- **Radians or degrees**, with one tap on `rad` above the keypad. Variables keep
  their values; formulas, graphs and the table follow the unit.
- **Several documents**, each with its own calculations, graphs, drawing, table
  and scripts. Name, copy, delete and switch between them in the settings, or
  by holding the settings icon. Exchange them as files. Everything is saved automatically, and a deleted
  document can be brought back until you delete another one.

In formulas, neighbouring letters form one name, so write
`a·x` rather than `ax`. `sin⁻¹(x)` means arcsine, and a number before a bracket
multiplies: `2(x+1)`.

Want to help testing? See [docs/TESTING.md](docs/TESTING.md), also in French.

## How it works

    Compose UI -> document, plotter, analysis (Rust, in the app)
               -> CasService (process :cas) -> JNI -> Rust -> Giac
               -> PythonService (process :python) -> JNI -> RustPython

The document owns every definition and sends Giac the ones a calculation needs.
Giac keeps nothing, so its process can be killed at any time without losing
work. It is asked to stop after 10 seconds and killed 2 seconds later. Some
inputs need that: with `f(x):=f(x+1)`, `f(1)` never checks Giac's own limit.

Giac always calculates in radians, because its own mode for degrees gets many
integrals wrong, such as that of `1/(1+x²)`. With degrees chosen, the bridge
converts the angles in the input, and back in the result.

Scripts have no time limit, but at most 400 MB of memory. **Stop** kills their
process, which always works.
They run without permissions, and the interpreter is built without access to
files, network or processes.

| Path | Role |
|---|---|
| `crates/mathelier-core` | Document, formula editor, evaluator, curve sampling, analysis, table, statistics, finance, steps, 3D renderer, geometry |
| `crates/core-jni` | `libcore_jni.so`, the above for the app |
| `crates/cas-core` | Engine-neutral CAS interface |
| `crates/giac-sys`, `crates/cas-giac` | Giac itself, and its safe wrapper |
| `crates/cas-jni` | `libcas_jni.so`, Giac for the `:cas` process |
| `crates/mathelier-python`, `crates/python-jni` | Python for the `:python` process, on [RustPython](https://rustpython.github.io) |
| `crates/cas-worker` | The same process isolation on desktop, for tests |
| `android/` | Kotlin/Compose app |

## Build

**On GitHub:** every push runs all tests, also in Android emulators, and
attaches these to the run (Actions tab): `mathelier-debug-apk` for phones,
`mathelier-emulator-apk` for emulators on Intel or AMD computers, `screenshots` and
`emulator-results`. Add a `DEBUG_KEYSTORE` secret, a base64
debug keystore, so that new versions install over old ones.

**On your computer,** with Linux or macOS: install [Rust](https://rustup.rs) and
Android Studio. In its SDK Manager, add SDK platform 36, build tools 36 and NDK
28.2.13676358. On a Mac, also run `xcode-select --install`.

| Script | What it does |
|---|---|
| `scripts/store_pictures.py` | Makes the phone pictures for Google Play from the screens that the tests draw. |
| `scripts/build_apk_emu_install.sh` | Builds the debug version for your emulator, installs it and starts it. If no emulator is running, it starts one. |
| `scripts/bundle_signing.sh` | Makes a signing key the first time, then builds, signs and checks the bundle (`.aab`) for the Play Console and the APKs, in `dist/` |

On a Mac you can also double-click the `.command` files with the same names.
The scripts download what else they need. The first build compiles Giac, which
takes 10 to 40 minutes.

The app needs Android 8 or later, on a 64-bit ARM or Intel processor.

### The signing key

Android only installs an update that is signed with the same key as the version
before it. You make this key once, for the first release.

1. Run `scripts/bundle_signing.sh`. It finds no key, asks you to choose a
   password, and makes the key in `~/.mathelier/release.keystore`.
2. Back up that file and the password in two safe places, such as a password
   manager and a USB stick. Never add them to this repository, which is public.
3. On another computer, copy the file to the same place before you run the
   script there. Otherwise it makes a different key.

To make the key yourself instead, with the `keytool` that comes with Java:

    mkdir -p ~/.mathelier
    keytool -genkeypair -keystore ~/.mathelier/release.keystore -alias release \
      -keyalg RSA -keysize 4096 -validity 10000

The script uses `release` as the key's name (alias), so keep that.

### Translations

A language is one file, such as
[`fr.json`](android/app/src/main/assets/i18n/fr.json): each English text and what
it is in that language. `{0}` stands for something that is filled in. Corrections
are very welcome, especially from people who teach maths in that language.

For a new language, copy a file, translate it and add the language to the list in
`core/Words.kt`. `scripts/translations.py` says what is missing or wrong, and
the tests refuse incomplete files.

### Release on Google Play

1. Run `scripts/bundle_signing.sh`, with the key from above.
2. In the [Play Console](https://play.google.com/console), create the app and
   upload `dist/mathelier-….aab` to an internal test.
3. Keep Play App Signing on. Google then signs what people install with a key of
   its own, and yours proves that an upload comes from you. If you lose yours,
   you can ask Google to accept a new one.
4. For the next upload, just run the script again. Google Play wants a higher
   version code each time, so the script counts up. After an upload from another
   computer, give it the number: `scripts/bundle_signing.sh 5`.

The scripts work in a clone and in a downloaded ZIP. Both know which commit they
are, which the app shows in its settings. A clone also lists what is new since
the last bundle, which helps with the release notes.

### Release on GitHub

Pushing a tag such as `v1.0.0` publishes the APKs, once all tests have passed.
In the repository's settings, under Secrets and variables, Actions, add:

- `RELEASE_KEYSTORE`: the output of `base64 < ~/.mathelier/release.keystore`
- `RELEASE_KEYSTORE_PASSWORD`: its password

Nobody can replace this key if you lose it. An APK from GitHub and the app from
Google Play have different signatures, so one can't update the other.

### Tests

On x86-64 Linux with JDK 21, after `scripts/fetch-giac.sh`:

    cargo test --release --workspace
    cargo build --release -p cas-jni -p core-jni -p python-jni
    cd android && ./gradlew testDebugUnitTest

The screen tests run Giac in the test process. The tests in `src/androidTest`
run the installed app on a device or emulator, with Giac in its isolated
process: `cd android && ../scripts/device-test.sh`. To refresh the pictures above, copy
`android/app/build/screenshots` to `docs/images`. The 3D picture comes from
`emulator-results`, because the simulator swaps red and blue there.

`crates/mathelier-core/tests/answers.jsonl` holds more than 500 calculations with
their answers according to mpmath and SymPy, from determinants to integrals. A
test compares the calculator with them. `scripts/reference_answers.py` writes the
file; with another seed as argument it tries other calculations.

What such comparisons showed to be wrong in Giac itself is corrected while it is
compiled: see `FIXES` in `crates/giac-sys/build.rs`.

`scripts/arm-test.sh` runs the Giac tests as the ARM code that phones use. The
emulators on GitHub are Intel ones, and some problems only exist on ARM.

After changing dependencies, run `scripts/licences.py`.

## Known limits

- `tsimplify` may answer with complex numbers, or with a form that is only
  equal for some values. `simplify` doesn't.
- A piecewise function that is redefined at a single point, such as with the
  condition `x=1`, can still get a derivative there. The same goes for conditions
  with letters, such as `x<a`.
- `solve` gives the solutions of a trigonometric equation within about one turn,
  and for `sin(2x)=1` only the first. The steps show all of them.
- Results longer than about 3,000 characters are shown as plain text.
- The table holds 26 columns of 500 rows, calculated as decimal numbers rather
  than exactly.
- Quartiles leave out the middle value, as TI calculators do; some programs use
  other methods. As in Giac, `stddev` divides by n and `stddevp` by n-1.
- In degrees, a few functions that mix angles with other numbers, such as
  `polar_coordinates`, are refused.
- Notes: at most 300 texts and formulas on a page. A definition that uses a
  variable defined further down is calculated once and doesn't follow it. A page
  has at most 30 pictures. Surfaces in 3D can't be added to it.
- Geometry: at most 400 objects and 12 paths. Its measurements are decimal
  numbers. Paths belong to points only, not to lines or circles.
- Python: scripts can't use files, the network, threads or packages such as
  NumPy. RustPython is about 3 to 4 times slower than standard Python. The
  calculator's functions take real numbers there, and those that need Giac, such
  as `f(x):=desolve(...)`, can't be called.
- A jump in a surface, such as in `floor(x)`, is drawn as a steep wall.
- Features narrower than about a pixel can be missed.
- On Android, Giac has no permissions and no access to the app's files. The
  desktop worker is a test tool without that sandbox: don't give it untrusted
  input.

## Licence

GPL-3.0-or-later. Giac is by Bernard Parisse and contributors, built from
GeoGebra's repository at the revision pinned in `scripts/fetch-giac.sh`. It is
linked with GMP and MPFR (LGPL). Scripts run on RustPython (MIT) with parts of
Python's standard library (PSF licence). Not affiliated with Texas Instruments.
