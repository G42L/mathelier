package io.github.g42l.mathelier.python

import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.LinkedBlockingQueue

/**
 * Collects what a script does, so that it reaches the screen in batches. A
 * script that prints faster than the app can show waits here.
 *
 * Types: `text`, `error`, `input`, `done`, and the events of mathelier-python.
 */
class EventQueue(private val changed: () -> Unit) : PythonHost {
    private class Event(val type: String, val content: StringBuilder)

    private val lock = Object()
    private val events = ArrayDeque<Event>()
    private var size = 0
    private val answers = LinkedBlockingQueue<String>()

    override fun write(text: String, error: Boolean) {
        val type = if (error) "error" else "text"
        for (piece in text.chunkedSequence(PIECE)) add(type, piece)
    }

    override fun event(json: String) = add(JSON, json)

    override fun input(): String? {
        answers.clear()
        add("input", "")
        return answers.take()
    }

    fun answer(line: String) = answers.put(line)

    fun done() = add("done", "")

    private fun add(type: String, content: String) {
        synchronized(lock) {
            while (size > LIMIT) lock.wait()
            val last = events.lastOrNull()
            if (last != null && last.type == type && type in TEXTS && last.content.length < PIECE) {
                last.content.append(content)
            } else {
                events.addLast(Event(type, StringBuilder(content)))
            }
            size += content.length + 1
        }
        changed()
    }

    /** The next events as a JSON array, or null if there are none. */
    fun take(): String? = synchronized(lock) {
        if (events.isEmpty()) return null
        val batch = JSONArray()
        var length = 0
        while (events.isNotEmpty() && length < BATCH) {
            val e = events.removeFirst()
            length += e.content.length
            batch.put(
                if (e.type == JSON) JSONObject(e.content.toString())
                else JSONObject().put("type", e.type).put("text", e.content.toString()),
            )
        }
        size = events.sumOf { it.content.length + 1 }
        lock.notifyAll()
        batch.toString()
    }

    private companion object {
        const val JSON = "json"
        val TEXTS = setOf("text", "error")
        const val PIECE = 10_000

        /** In characters. Android limits a message to about 500,000. */
        const val BATCH = 50_000
        const val LIMIT = 200_000
    }
}
