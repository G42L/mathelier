package io.github.g42l.mathelier.core

enum class GeometryTool(val key: String, private val english: String) {
    Move("move", word("Move")),
    Point("point", word("Point")),
    Segment("segment", word("Segment")),
    Line("line", word("Line")),
    Circle("circle", word("Circle")),
    Polygon("polygon", word("Polygon")),
    Midpoint("midpoint", word("Midpoint")),
    Perpendicular("perpendicular", word("Perpendicular")),
    Parallel("parallel", word("Parallel")),
    Bisector("bisector", word("Perpendicular bisector")),
    Measure("measure", word("Measure")),
    Angle("angle", word("Angle")),
    Reflect("reflect", word("Reflect")),
    Rotate("rotate", word("Rotate")),
    Translate("translate", word("Translate")),
    Scale("scale", word("Scale")),
    Locus("locus", word("Path of a point")),
    Delete("delete", word("Delete"));

    val label get() = tr(english)
}

enum class DrawnKind { Point, Line, Circle, Polygon, Text, Angle, Path }

/** An object to draw, in the coordinates of the plane. */
data class Drawn(
    val id: Long,
    val kind: DrawnKind,
    /** The text of a measurement, and a description of anything else. */
    val text: String,
    val name: String,
    val points: List<Pair<Double, Double>>,
    /** Of a path: x and y by turns. */
    val pieces: List<DoubleArray>,
    /** Where the text of a measurement goes. */
    val label: Pair<Double, Double>?,
    val radius: Double,
    val movable: Boolean,
    /** Part of the construction in progress. */
    val chosen: Boolean,
)

/** The numbers of a measurement, each with the variable that follows it, if any. */
data class Measured(val id: Long, val quantities: List<Quantity>)

data class Quantity(val what: String, val value: String, val name: String)

/** What a rotation or a scaling does: [value] is an angle in degrees or a factor. */
data class Amount(val id: Long, val isAngle: Boolean, val value: Double) {
    val label: String get() = value.toBigDecimal().stripTrailingZeros().toPlainString()
}

data class Geometry(
    val objects: List<Drawn>,
    val hint: String,
    val view: GraphView,
    val canUndo: Boolean,
    val canRedo: Boolean,
)

/** A finger's position in the plane, how far off it may be, and the grid. */
data class Touch(val x: Double, val y: Double, val reach: Double, val grid: Double)
