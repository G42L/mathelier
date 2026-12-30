package io.github.g42l.mathelier.math

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.Edit
import io.github.g42l.mathelier.core.EditorState
import io.github.g42l.mathelier.core.tr

/** An editable formula. Keys come from the keypad; touch moves the cursor. */
@Composable
fun MathField(
    editor: EditorState,
    label: String,
    active: Boolean,
    onEdit: (Edit) -> Unit,
    onActivate: () -> Unit,
    /** Held: time for a menu. */
    onHold: () -> Unit,
    modifier: Modifier = Modifier,
    /** For a real keyboard. Returns whether the key was understood. */
    onKey: (android.view.KeyEvent) -> Boolean = { false },
    /** Takes the keys right away, without a tap. */
    ready: Boolean = false,
) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(ready) { if (ready) focus.requestFocus() }
    val ink = MaterialTheme.colorScheme.onSurface
    val accent = MaterialTheme.colorScheme.primary
    val block = rememberMathBlock(editor.row, 24.sp, ink)
    val current by rememberUpdatedState(block)
    val density = LocalDensity.current
    val hold by rememberUpdatedState(onHold)
    val margin = with(density) { 14.dp.toPx() }
    val across = rememberScrollState()
    val down = rememberScrollState()

    // Keep the cursor in sight.
    LaunchedEffect(block) {
        val cursor = block.cursor ?: return@LaunchedEffect
        val x = cursor.x + margin
        if (across.viewportSize > 0) {
            if (x < across.value + margin) across.scrollTo((x - margin).toInt().coerceAtLeast(0))
            if (x > across.value + across.viewportSize - margin) {
                across.scrollTo((x - across.viewportSize + margin).toInt())
            }
        }
        val top = block.ascent + cursor.top
        val bottom = block.ascent + cursor.bottom + 2 * margin
        if (down.viewportSize > 0) {
            if (top < down.value) down.scrollTo(top.toInt().coerceAtLeast(0))
            if (bottom > down.value + down.viewportSize) down.scrollTo((bottom - down.viewportSize).toInt())
        }
    }

    // The cursor is solid right after a key press, then blinks.
    val blink by rememberInfiniteTransition(label = "cursor").animateFloat(
        initialValue = 1f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            keyframes {
                durationMillis = 1_060
                1f at 0 using LinearEasing
                1f at 529 using LinearEasing
                0f at 530 using LinearEasing
                0f at 1_059 using LinearEasing
            },
            RepeatMode.Restart,
        ),
        label = "cursor",
    )

    Box(
        modifier
            .border(
                if (active) 2.dp else 1.dp,
                if (active) accent else MaterialTheme.colorScheme.outline,
                RoundedCornerShape(12.dp),
            )
            .heightIn(min = 60.dp, max = 180.dp)
            .focusRequester(focus)
            .onKeyEvent { onKey(it.nativeKeyEvent) }
            .focusable()
            .semantics(mergeDescendants = true) {
                contentDescription = label
                stateDescription = when {
                    editor.empty -> tr("Empty")
                    editor.text.isEmpty() -> tr("Not complete yet")
                    else -> editor.text
                }
                // Says what a key has changed.
                liveRegion = LiveRegionMode.Polite
                onClick(label = tr("Edit")) {
                    onActivate()
                    true
                }
                onLongClick(label = tr("Copy or paste")) {
                    hold()
                    true
                }
            }
            .pointerInput(Unit) {
                val touch = { at: Offset ->
                    focus.requestFocus()
                    onActivate()
                    val b = current
                    val free = (size.height - b.height) / 2
                    val y = if (free > margin) at.y - free else at.y + down.value - margin
                    b.nearest(at.x + across.value - margin, y - b.ascent)?.let {
                        onEdit(Edit.move(it.path, it.pos))
                    }
                    Unit
                }
                // Held, the cursor comes along, because that is where to paste.
                detectTapGestures(onLongPress = { touch(it); hold() }, onTap = touch)
            },
        contentAlignment = Alignment.CenterStart,
    ) {
        if (editor.empty) {
            Text(label, Modifier.padding(start = 18.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Box(Modifier.horizontalScroll(across).verticalScroll(down).padding(14.dp)) {
            Canvas(with(density) { Modifier.size((block.width + margin / 4).coerceAtMost(4 * MAX_WIDTH).toDp(), block.height.coerceAtMost(4 * MAX_WIDTH).toDp()) }) {
                block.draw(this, 0f, block.ascent)
                val cursor = block.cursor
                if (active && cursor != null) {
                    drawLine(
                        accent,
                        Offset(cursor.x, block.ascent + cursor.top),
                        Offset(cursor.x, block.ascent + cursor.bottom),
                        2.dp.toPx(),
                        alpha = blink,
                    )
                }
            }
        }
    }
}
