package dev.quire.cas

import org.json.JSONObject

sealed interface CasReply {
    data class Value(val exact: String, val approx: String?) : CasReply

    /** [engineRestarted] means that variables stored in the engine are gone. */
    data class Failure(val message: String, val engineRestarted: Boolean = false) : CasReply

    companion object {
        /** `{"Ok":{exact,approx}}` or `{"Err":{kind,message}}`, from cas-core. */
        fun parse(json: String): CasReply {
            val root = JSONObject(json)
            root.optJSONObject("Ok")?.let {
                val approx = if (it.isNull("approx")) null else it.getString("approx")
                return Value(it.getString("exact"), approx)
            }
            val error = root.getJSONObject("Err")
            val detail = error.optString("message")
            return Failure(
                when (error.getString("kind")) {
                    "syntax" -> "Syntax error: $detail"
                    "timeout" -> "Stopped: time limit reached"
                    "crashed" -> "The engine stopped unexpectedly"
                    else -> detail
                },
            )
        }
    }
}
