package dev.quire.cas

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.RemoteException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull

/** App-side handle to [CasService]. Use it from the main thread only. */
class CasClient(context: Context) {
    private val context = context.applicationContext
    private val oneAtATime = Mutex()

    private var connection: ServiceConnection? = null
    private var service: Messenger? = null

    private class Request(val id: Int, val message: Message) {
        val answer = CompletableDeferred<CasReply>()
    }

    private var pending: Request? = null
    private var lastId = 0

    private val incoming = Messenger(
        object : Handler(Looper.getMainLooper()) {
            override fun handleMessage(msg: Message) {
                val request = pending
                if (request == null || msg.arg1 != request.id) return // abandoned request
                when (msg.what) {
                    CasService.MSG_RESULT ->
                        request.answer.complete(
                            CasReply.parse(msg.data.getString(CasService.KEY_JSON)!!),
                        )
                    CasService.MSG_KILLED -> engineLost("Stopped: time limit reached")
                }
            }
        },
    )

    suspend fun evaluate(expression: String, limitMillis: Long = 10_000): CasReply =
        oneAtATime.withLock {
            val id = ++lastId
            val message = Message.obtain(null, CasService.MSG_EVALUATE, id, 0)
            message.replyTo = incoming
            message.data = Bundle().apply {
                putString(CasService.KEY_EXPRESSION, expression)
                putLong(CasService.KEY_LIMIT, limitMillis)
            }
            val request = Request(id, message)
            pending = request
            try {
                if (service != null) send(request) else connect()
                // Last resort, in case the service never starts or never answers.
                withTimeoutOrNull(limitMillis + CasService.GRACE_MILLIS + 5_000) {
                    request.answer.await()
                } ?: run {
                    disconnect()
                    CasReply.Failure("The engine did not answer", engineRestarted = true)
                }
            } finally {
                pending = null
            }
        }

    /** Aborts the running calculation by ending the engine process. */
    fun stop() {
        if (pending == null) return
        try {
            service?.send(Message.obtain(null, CasService.MSG_STOP))
        } catch (_: RemoteException) {
            // Already gone.
        }
        engineLost("Stopped")
    }

    fun close() {
        // Also ends a calculation that is still running.
        stop()
        disconnect()
    }

    private fun send(request: Request) {
        try {
            service?.send(request.message)
        } catch (_: RemoteException) {
            engineLost("The engine stopped unexpectedly")
        }
    }

    private fun connect() {
        if (connection != null) return
        val connecting = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName, binder: IBinder) {
                if (connection !== this) return
                service = Messenger(binder)
                pending?.let(::send)
            }

            override fun onServiceDisconnected(name: ComponentName) {
                if (connection === this) engineLost("The engine stopped unexpectedly")
            }
        }
        connection = connecting
        context.bindService(
            Intent(context, CasService::class.java),
            connecting,
            Context.BIND_AUTO_CREATE,
        )
    }

    private fun engineLost(reason: String) {
        // Rebinding from scratch avoids Android's growing delay before it
        // restarts a crashed service by itself.
        disconnect()
        pending?.answer?.complete(CasReply.Failure(reason, engineRestarted = true))
    }

    private fun disconnect() {
        connection?.let(context::unbindService)
        connection = null
        service = null
    }
}
