package io.github.g42l.mathelier.core

/** A piece of the page with notes: either [formula] or a text. */
data class Note(val id: Long, val text: String, val title: Boolean, val formula: NoteFormula?)

data class NoteFormula(
    val entry: Entry,
    /** The result says nothing that the formula doesn't. */
    val plain: Boolean,
    /** The formula equals its result, unlike an equation and its solutions. */
    val equal: Boolean,
    val definition: Boolean,
    /** What the variable is by now, if it was changed elsewhere. */
    val changed: String?,
)

data class Notes(val items: List<Note>, val canUndo: Boolean, val canRedo: Boolean)
