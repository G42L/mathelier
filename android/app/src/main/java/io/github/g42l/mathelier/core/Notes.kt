package io.github.g42l.mathelier.core

/** A piece of the page with notes: a text unless it is one of the others. */
data class Note(
    val id: Long,
    val text: String = "",
    val title: Boolean = false,
    val formula: NoteFormula? = null,
    val graph: NoteGraph? = null,
    val drawing: NoteDrawing? = null,
) {
    val isPicture get() = graph != null || drawing != null
}

/** A copy of what Graphs showed, which follows the variables. */
data class NoteGraph(
    val view: GraphView,
    /** The height for a width of 1. */
    val ratio: Double,
    val plots: List<Plot>,
    val scatters: List<Scatter>,
    val features: List<Feature>,
    /** Those that the graphs use. */
    val variables: List<Variable>,
    val area: NoteArea?,
    val tangent: NoteTangent?,
)

/** A shaded area below the graph [plot]; its ends are as they were typed. */
data class NoteArea(val plot: Long, val from: String, val to: String, val size: String?, val integral: String?, val shade: Enclosed)

/** The line that touches a graph at [x]. */
data class NoteTangent(val x: Double, val line: Tangent)

/** What Graphs shows besides the curves. */
data class Marks(val features: String? = null, val area: MarkedArea? = null, val tangent: MarkedTangent? = null)

data class MarkedArea(val plot: Long, val other: Long?, val from: String, val to: String)

data class MarkedTangent(val plot: Long, val x: Double)

/** A copy of what Geometry showed. */
data class NoteDrawing(val view: GraphView, val ratio: Double, val objects: List<Drawn>)

data class NoteFormula(
    val entry: Entry,
    /** The result says nothing that the formula doesn't. */
    val plain: Boolean,
    /** The formula equals its result, unlike an equation and its solutions. */
    val equal: Boolean,
    val definition: Boolean,
    /** What the variable is by now, if it was changed elsewhere. */
    val changed: String?,
    /** The steps are on the page too. */
    val unfolded: Boolean,
    /** The same as long as the steps are. */
    val worked: String,
)

data class Notes(val items: List<Note>, val canUndo: Boolean, val canRedo: Boolean)
