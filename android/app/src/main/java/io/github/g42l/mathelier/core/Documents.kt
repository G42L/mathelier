package io.github.g42l.mathelier.core

import android.util.AtomicFile
import java.io.File
import java.io.IOException
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/**
 * The documents on this device. Each has a file of its own, so that no
 * operation on one can harm another. A list keeps their names and which one is
 * open; if it is lost, it is made again from the files.
 *
 * Before version 1.3.0 there was one document, `document.json`, and a copy of
 * the one before it, `previous.json`. Both are still where they were.
 */
class Documents(private val folder: File) {
    data class Item(val id: String, val name: String)

    private val others = File(folder, "documents")
    private val list = AtomicFile(File(folder, "documents.json"))

    var all: List<Item> = emptyList()
        private set
    private var openId = FIRST

    /** The last one that was deleted, which can still be brought back. */
    var deleted: Item? = null
        private set

    val open: Item get() = all.first { it.id == openId }

    init {
        val saved = try {
            JSONObject(list.readFully().decodeToString())
        } catch (_: IOException) {
            JSONObject()
        } catch (_: JSONException) {
            JSONObject()
        }
        deleted = saved.optJSONObject("deleted")?.let(::item)?.takeIf { hasFile(it.id) }
        openId = saved.optString("open", FIRST)
        val known = saved.optJSONArray("items")?.let { a -> List(a.length()) { a.optJSONObject(it)?.let(::item) } }
            .orEmpty().filterNotNull().distinctBy { it.id }
            .filter { it.id != deleted?.id && (it.id == openId || hasFile(it.id)) }
        // Also those that the list doesn't have, whatever the reason.
        val missing = ids().filter { id -> id != deleted?.id && known.none { it.id == id } }
            .map { Item(it, if (it == PREVIOUS) tr("Previous document") else numbered(number(it))) }
        all = known + missing
        if (all.isEmpty()) all = listOf(Item(FIRST, numbered(1)))
        if (all.none { it.id == openId }) openId = all.first().id
    }

    private fun item(o: JSONObject): Item? {
        val id = o.optString("id")
        val name = o.optString("name")
        return if (isId(id) && name.isNotBlank()) Item(id, name) else null
    }

    private fun numbered(n: Int) = tr("Document {0}", n)

    private fun isId(id: String) = id == FIRST || id == PREVIOUS || number(id) > 1

    /** `d2` is the second one. */
    private fun number(id: String): Int = if (id == FIRST) 1 else id.removePrefix("d").toIntOrNull() ?: 0

    private fun base(id: String): File =
        if (id == FIRST || id == PREVIOUS) File(folder, "$id.json") else File(others, "$id.json")

    /** Android's older versions keep the last good version beside the file while writing. */
    private fun hasFile(id: String) = base(id).exists() || File(base(id).path + ".bak").exists()

    private fun ids(): List<String> {
        val numbers = others.list().orEmpty()
            .map { it.removeSuffix(".bak") }.filter { it.endsWith(".json") }.map { it.removeSuffix(".json") }
            .distinct().filter { number(it) > 1 && it != FIRST }.sortedBy(::number)
        return (listOf(FIRST, PREVIOUS) + numbers).filter(::hasFile)
    }

    private fun store() {
        fun json(item: Item) = JSONObject().put("id", item.id).put("name", item.name)
        val o = JSONObject().put("open", openId).put("items", JSONArray(all.map(::json)))
        deleted?.let { o.put("deleted", json(it)) }
        // Without space for it, the names are made again at the next start.
        write(list, o.toString())
    }

    /** When the document was last changed, or null if it was never saved. */
    fun changed(id: String): Long? = base(id).lastModified().takeIf { it > 0 }

    /** Throws an [IOException] if there is nothing. */
    fun read(id: String): String = AtomicFile(base(id)).readFully().decodeToString()

    /** The version before stays in place if this fails, as with a full storage. */
    fun write(id: String, text: String): Boolean {
        if (id != FIRST && id != PREVIOUS) others.mkdirs()
        return write(AtomicFile(base(id)), text)
    }

    private fun write(file: AtomicFile, text: String): Boolean {
        val out = try {
            file.startWrite()
        } catch (_: IOException) {
            return false
        }
        return try {
            out.write(text.toByteArray())
            file.finishWrite(out)
            true
        } catch (_: IOException) {
            file.failWrite(out)
            false
        }
    }

    /** Puts a file that can't be read out of the way, for inspection. */
    fun setAside(id: String) {
        base(id).renameTo(File(base(id).path + ".unreadable"))
    }

    /** Adds a document with this content, or returns null if there is no space for it. */
    fun add(text: String, name: String? = null, after: String? = null): Item? {
        val used = (all + listOfNotNull(deleted)).map { number(it.id) } + ids().map(::number)
        val n = (used.maxOrNull() ?: 0).coerceAtLeast(1) + 1
        val item = Item("d$n", clean(name) ?: numbered(n))
        if (!write(item.id, text)) return null
        val at = all.indexOfFirst { it.id == after }
        all = if (at < 0) all + item else all.take(at + 1) + item + all.drop(at + 1)
        store()
        return item
    }

    fun choose(id: String) {
        require(all.any { it.id == id })
        openId = id
        store()
    }

    fun rename(id: String, name: String) {
        val new = clean(name) ?: return
        all = all.map { if (it.id == id) it.copy(name = new) else it }
        store()
    }

    /** Another one has to be open. The one that was deleted before is gone. */
    fun delete(id: String) {
        require(id != openId)
        val item = all.first { it.id == id }
        val before = deleted
        all = all - item
        deleted = item
        store()
        before?.let { AtomicFile(base(it.id)).delete() }
    }

    fun bringBack() {
        val item = deleted ?: return
        deleted = null
        all = all + item
        store()
    }

    private fun clean(name: String?): String? =
        name?.filter { !it.isISOControl() }?.trim()?.take(MAX_NAME)?.ifEmpty { null }

    companion object {
        const val FIRST = "document"
        const val PREVIOUS = "previous"
        const val MAX_NAME = 60
    }
}
