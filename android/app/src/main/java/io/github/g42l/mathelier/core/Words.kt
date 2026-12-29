package io.github.g42l.mathelier.core

import android.content.res.AssetManager
import org.json.JSONObject

/** The languages with a file in `assets/i18n`, by their own names. English needs none. */
enum class Language(val code: String, val title: String) {
    English("en", "English"),
    German("de", "Deutsch"),
    Spanish("es", "Español"),
    French("fr", "Français"),
    Italian("it", "Italiano"),
    Dutch("nl", "Nederlands"),
    Portuguese("pt", "Português"),
    Swedish("sv", "Svenska"),
}

/** The texts of the app in the chosen language. The English text is the key. */
object Words {
    @Volatile
    private var words: Map<String, String> = emptyMap()

    /** Returns the texts, for the messages of the core. */
    fun load(language: Language, assets: AssetManager): Map<String, String> {
        words = if (language == Language.English) emptyMap() else {
            val text = assets.open("i18n/${language.code}.json").bufferedReader().use { it.readText() }
            val o = JSONObject(text)
            o.keys().asSequence().associateWith(o::getString)
        }
        return words
    }

    fun find(text: String): String = words[text] ?: text
}

private val Place = Regex("""\{(\d)\}""")

/** [text] in the user's language, with [values] in the places `{0}`, `{1}`. */
fun tr(text: String, vararg values: Any?): String {
    val found = Words.find(text)
    if (values.isEmpty()) return found
    return Place.replace(found) { m ->
        val i = m.groupValues[1].toInt()
        // Lambdas give the replacement as it is, without looking for `$1`.
        if (i < values.size) values[i].toString() else m.value
    }
}

/** Marks a text that is translated later; `scripts/translations.py` finds it. */
fun word(text: String): String = text
