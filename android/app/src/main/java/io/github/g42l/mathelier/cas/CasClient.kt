package io.github.g42l.mathelier.cas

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
import android.os.SystemClock
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull

/** App-side handle to [CasService]. Use it from the main thread only. */
class CasClient(context: Context) : Cas {
    private val context = context.applicationContext
    private val oneAtATime = Mutex()

    private var connection: ServiceConnection? = null
    private var service: Messenger? = null

    private class Request(val id: Int, val message: Message) {
        val answer = CompletableDeferred<String>()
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
                        request.answer.complete(msg.data.getString(CasService.KEY_JSON)!!)
                    CasService.MSG_KILLED -> engineLost(TIMEOUT)
                }
            }
        },
    )

    override suspend fun evaluate(setup: List<String>, expression: String): String =
        oneAtATime.withLock {
            val start = SystemClock.elapsedRealtime()
            val result = evaluateOnce(setup, expression)
            // After a process has ended, Android can hand out the connection to
            // it for a moment. A calculation that really crashes does so twice.
            if (result != CRASHED || SystemClock.elapsedRealtime() - start > 1_000) return@withLock result
            delay(300)
            evaluateOnce(setup, expression)
        }

    private suspend fun evaluateOnce(setup: List<String>, expression: String): String {
        val id = ++lastId
        val message = Message.obtain(null, CasService.MSG_EVALUATE, id, 0)
        message.replyTo = incoming
        message.data = Bundle().apply {
            putStringArray(CasService.KEY_SETUP, setup.toTypedArray())
            putString(CasService.KEY_EXPRESSION, expression)
            putLong(CasService.KEY_LIMIT, LIMIT_MILLIS)
        }
        val request = Request(id, message)
        pending = request
        return try {
            if (service != null) send(request) else connect()
            // Last resort, in case the service never starts or never answers.
            withTimeoutOrNull(LIMIT_MILLIS + CasService.GRACE_MILLIS + 5_000) {
                request.answer.await()
            } ?: run {
                disconnect()
                CRASHED
            }
        } finally {
            pending = null
        }
    }

    /** Ends the engine process: native code cannot be interrupted otherwise. */
    override fun stop() {
        if (pending == null) return
        try {
            service?.send(Message.obtain(null, CasService.MSG_STOP))
        } catch (_: RemoteException) {
            // Already gone.
        }
        engineLost(STOPPED)
    }

    override fun close() {
        // Also ends a calculation that is still running.
        stop()
        disconnect()
    }

    private fun send(request: Request) {
        try {
            service?.send(request.message)
        } catch (_: RemoteException) {
            engineLost(CRASHED)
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
                if (connection === this) engineLost(CRASHED)
            }
        }
        connection = connecting
        context.bindService(
            Intent(context, CasService::class.java),
            connecting,
            Context.BIND_AUTO_CREATE,
        )
    }

    private fun engineLost(result: String) {
        // Rebinding from scratch avoids Android's growing delay before it
        // restarts a crashed service by itself.
        disconnect()
        pending?.answer?.complete(result)
    }

    private fun disconnect() {
        connection?.let(context::unbindService)
        connection = null
        service = null
    }

    private companion object {
        const val LIMIT_MILLIS = 10_000L
        const val TIMEOUT = """{"Err":{"kind":"timeout"}}"""
        const val CRASHED = """{"Err":{"kind":"crashed"}}"""
        const val STOPPED = """{"Err":{"kind":"evaluation","message":"Stopped"}}"""
    }
}
