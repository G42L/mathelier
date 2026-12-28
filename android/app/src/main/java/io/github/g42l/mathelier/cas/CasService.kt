package io.github.g42l.mathelier.cas

import android.app.Service
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.Process
import android.os.RemoteException
import java.util.concurrent.Executors

/**
 * Hosts Giac in the isolated `:cas` process.
 *
 * Giac normally stops itself at the time limit. If it doesn't, the watchdog
 * on the main thread kills this process, which is the only way to stop
 * native code that is stuck.
 */
class CasService : Service() {
    private val main = Handler(Looper.getMainLooper())
    private val giac = Executors.newSingleThreadExecutor()
    private val native by lazy { NativeCas() }

    private val incoming = Messenger(
        object : Handler(Looper.getMainLooper()) {
            override fun handleMessage(msg: Message) {
                when (msg.what) {
                    MSG_EVALUATE -> evaluate(msg.arg1, msg.data, msg.replyTo)
                    MSG_STOP -> die()
                    else -> super.handleMessage(msg)
                }
            }
        },
    )

    override fun onBind(intent: Intent): IBinder = incoming.binder

    private fun evaluate(id: Int, request: Bundle, replyTo: Messenger) {
        val setup = request.getStringArray(KEY_SETUP) ?: emptyArray()
        val expression = request.getString(KEY_EXPRESSION).orEmpty()
        val limit = request.getLong(KEY_LIMIT)
        val watchdog = Runnable {
            reply(replyTo, MSG_KILLED, id, null)
            die()
        }
        main.postDelayed(watchdog, limit + GRACE_MILLIS)
        giac.execute {
            val json = native.evaluate(setup, expression, limit)
            main.post {
                main.removeCallbacks(watchdog)
                reply(replyTo, MSG_RESULT, id, json)
            }
        }
    }

    private fun reply(to: Messenger, what: Int, id: Int, json: String?) {
        val message = Message.obtain(null, what, id, 0)
        message.data = Bundle().apply { putString(KEY_JSON, json) }
        try {
            to.send(message)
        } catch (_: RemoteException) {
            // The app is gone; nobody is waiting for this answer.
        }
    }

    private fun die() = Process.killProcess(Process.myPid())

    companion object {
        const val MSG_EVALUATE = 1
        const val MSG_STOP = 2
        const val MSG_RESULT = 3
        const val MSG_KILLED = 4
        const val KEY_SETUP = "setup"
        const val KEY_EXPRESSION = "expression"
        const val KEY_LIMIT = "limit"
        const val KEY_JSON = "json"

        /** Extra time for Giac to stop on its own before the process is killed. */
        const val GRACE_MILLIS = 2_000L
    }
}
