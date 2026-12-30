package io.github.g42l.mathelier.ui

import android.content.res.Configuration
import android.view.KeyCharacterMap
import android.view.KeyEvent
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import io.github.g42l.mathelier.core.Edit
import io.github.g42l.mathelier.core.EditorState

/** Whether a real keyboard is connected. */
@Composable
fun hasKeyboard(): Boolean = LocalConfiguration.current.let {
    it.keyboard == Configuration.KEYBOARD_QWERTY && it.hardKeyboardHidden != Configuration.HARDKEYBOARDHIDDEN_YES
}

/** Letters that a formula understands, besides signs. */
private fun isWord(c: Char) = c in 'a'..'z' || c in 'A'..'Z' || c in '0'..'9' || c in 'α'..'ω' || c in 'Α'..'Ω'

/**
 * Turns a real keyboard's keys into changes of a formula: `/` starts a
 * fraction, `^` a power, and the space bar leaves them.
 */
class FormulaKeys(private val editor: () -> EditorState, private val onEdit: (Edit) -> Unit, private val clipboard: Clipboard) {
    interface Clipboard {
        fun copy(text: String)
        /** The text as a formula, if there is any. */
        fun paste(): String?
    }

    private var last = ' '

    /** Types a character. Returns whether it means something in a formula. */
    fun type(c: Char): Boolean {
        val before = last
        last = c
        when (c) {
            '/', '÷' -> onEdit(Edit.insert("frac"))
            '^', 'ˆ' -> onEdit(Edit.insert("power"))
            '²' -> onEdit(Edit.insert("square"))
            '√' -> onEdit(Edit.insert("sqrt"))
            '(' -> onEdit(Edit.insert("paren"))
            '[' -> onEdit(Edit.insert("list"))
            '|' -> onEdit(Edit.insert("abs"))
            // These close what the cursor is in.
            ']', ' ' -> onEdit(Edit.Right)
            '*', '×', '·' -> onEdit(Edit.type("·"))
            '-', '−' -> onEdit(Edit.type("−"))
            ':' -> onEdit(Edit.type("≔"))
            '=' -> when (before) {
                // := was complete with the colon.
                ':' -> Unit
                '<', '>' -> {
                    onEdit(Edit.Backspace)
                    onEdit(Edit.type(if (before == '<') "≤" else "≥"))
                }
                else -> onEdit(Edit.type("="))
            }
            '\'', '′' -> onEdit(Edit.type("′"))
            ')', '+', ',', '.', '<', '>', '!', '_', '≤', '≥', '≠', 'π', '∞', '→' -> onEdit(Edit.type(c.toString()))
            else -> {
                if (!isWord(c)) return false
                onEdit(Edit.type(c.toString()))
            }
        }
        return true
    }

    /** Returns whether the key was for the formula. */
    fun press(event: KeyEvent, onEnter: () -> Unit, onHide: () -> Unit): Boolean {
        if (event.action != KeyEvent.ACTION_DOWN) return false
        // The right Alt key types signs, also together with Ctrl.
        if ((event.isCtrlPressed || event.isMetaPressed) && !event.isAltPressed) return shortcut(event)
        when (event.keyCode) {
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> onEnter()
            KeyEvent.KEYCODE_DPAD_LEFT -> onEdit(Edit.Left)
            KeyEvent.KEYCODE_DPAD_RIGHT -> onEdit(Edit.Right)
            KeyEvent.KEYCODE_DPAD_UP -> onEdit(Edit.Up)
            KeyEvent.KEYCODE_DPAD_DOWN -> onEdit(Edit.Down)
            KeyEvent.KEYCODE_MOVE_HOME -> onEdit(Edit.move(emptyList(), 0))
            KeyEvent.KEYCODE_MOVE_END -> onEdit(Edit.move(emptyList(), Int.MAX_VALUE))
            KeyEvent.KEYCODE_DEL -> onEdit(Edit.Backspace)
            KeyEvent.KEYCODE_FORWARD_DEL -> {
                val before = editor().row
                onEdit(Edit.Right)
                // At the end there is nothing to delete.
                if (editor().row != before) onEdit(Edit.Backspace)
            }
            KeyEvent.KEYCODE_ESCAPE -> onHide()
            // A comma on some keyboards, but always meant as a point.
            KeyEvent.KEYCODE_NUMPAD_DOT, KeyEvent.KEYCODE_NUMPAD_COMMA -> type('.')
            else -> {
                val code = event.unicodeChar
                val c = (code and KeyCharacterMap.COMBINING_ACCENT_MASK).toChar()
                if (code and KeyCharacterMap.COMBINING_ACCENT != 0) {
                    // French and Swedish keyboards wait for a letter after ^.
                    if (c != '^' && c != 'ˆ') return false
                    type('^')
                    last = DEAD
                    return true
                }
                if (code == 0) return false
                // The space that people type to get a ^ from such a key.
                if (c == ' ' && last == DEAD) {
                    last = ' '
                    return true
                }
                return type(c)
            }
        }
        last = ' '
        return true
    }

    private fun shortcut(event: KeyEvent): Boolean {
        when (event.keyCode) {
            KeyEvent.KEYCODE_Z -> onEdit(Edit.Undo)
            KeyEvent.KEYCODE_C -> clipboard.copy(editor().text)
            KeyEvent.KEYCODE_X -> {
                clipboard.copy(editor().text)
                onEdit(Edit.Clear)
            }
            KeyEvent.KEYCODE_V -> clipboard.paste()?.let { onEdit(Edit.put(it)) }
            KeyEvent.KEYCODE_DEL -> onEdit(Edit.Clear)
            else -> return false
        }
        return true
    }

    private companion object {
        const val DEAD = '\u0302'
    }
}

private const val MAX_PASTE = 2_000

/** Copied text as a formula, with signs as other apps write them. */
internal fun asFormula(copied: String): String? =
    copied.trim().removePrefix("=").replace(Regex("\\s+"), " ")
        .replace('×', '*').replace('⋅', '*').replace('÷', '/').replace('−', '-').replace('–', '-')
        .take(MAX_PASTE).trim().ifEmpty { null }
