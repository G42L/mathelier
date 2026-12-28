package io.github.g42l.mathelier.ui

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue

enum class Token { Keyword, Text, Number, Comment }

private const val KEYWORDS =
    "and|as|assert|async|await|break|case|class|continue|def|del|elif|else|except|False|finally|for|from|global|" +
        "if|import|in|is|lambda|match|None|nonlocal|not|or|pass|raise|return|True|try|while|with|yield"

private val tokens = Regex(
    "(\"\"\"[\\s\\S]*?(?:\"\"\"|$(?![\\s\\S]))|'''[\\s\\S]*?(?:'''|$(?![\\s\\S]))" +
        "|\"(?:\\\\.|[^\"\\\\\\n])*\"?|'(?:\\\\.|[^'\\\\\\n])*'?)" +
        "|(#.*)" +
        "|\\b($KEYWORDS)\\b" +
        "|(?<![\\w.])(\\d[\\w.]*)",
)

fun pythonTokens(source: String): List<Pair<IntRange, Token>> = tokens.findAll(source).map {
    it.range to when {
        it.groups[1] != null -> Token.Text
        it.groups[2] != null -> Token.Comment
        it.groups[3] != null -> Token.Keyword
        else -> Token.Number
    }
}.toList()

private const val INDENT = 4
private val leaves = Regex("(return|pass|break|continue|raise)\\b.*")

/** Indents after Enter and removes a whole level with one backspace. */
fun afterTyping(old: TextFieldValue, new: TextFieldValue): TextFieldValue {
    val at = new.selection.start
    if (!new.selection.collapsed || !old.selection.collapsed) return new
    val added = new.text.length - old.text.length
    if (added == 1 && at > 0 && at == old.selection.start + 1 && new.text[at - 1] == '\n') {
        val line = new.text.substring(0, at - 1).substringAfterLast('\n')
        val content = line.trimStart(' ')
        var indent = line.length - content.length
        if (content.substringBefore('#').trimEnd().endsWith(':')) indent += INDENT
        else if (leaves.matches(content)) indent = maxOf(0, indent - INDENT)
        return new.insert(" ".repeat(indent))
    }
    if (added == -1 && at == old.selection.start - 1 && old.text[at] == ' ') {
        val before = new.text.substring(0, at).substringAfterLast('\n')
        val extra = before.length % INDENT
        if (extra > 0 && before.isBlank() && (before.length + 1) % INDENT == 0) {
            return new.copy(text = new.text.removeRange(at - extra, at), selection = TextRange(at - extra))
        }
    }
    return new
}

/** Types [text] at the cursor. */
fun TextFieldValue.insert(text: String): TextFieldValue = copy(
    text = this.text.replaceRange(selection.min, selection.max, text),
    selection = TextRange(selection.min + text.length),
    composition = null,
)

/** Spaces up to the next level. */
fun TextFieldValue.indented(): TextFieldValue {
    val column = text.substring(0, selection.min).substringAfterLast('\n').length
    return insert(" ".repeat(INDENT - column % INDENT))
}
