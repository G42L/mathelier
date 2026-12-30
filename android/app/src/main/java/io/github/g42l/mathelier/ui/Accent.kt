package io.github.g42l.mathelier.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

/** The colour of the app's icon. */
val Gold = Color(0xFFF2B22E)

private val Presets = listOf(
    Gold to word("Gold"), Color(0xFFEF7B2D) to word("Orange"), Color(0xFFD9483B) to word("Red"),
    Color(0xFFE0608F) to word("Pink"), Color(0xFF8E63CE) to word("Purple"), Color(0xFF3D7DD8) to word("Blue"),
    Color(0xFF1A9E9E) to word("Teal"), Color(0xFF3FA45B) to word("Green"),
)

internal fun contrast(a: Color, b: Color): Float {
    val (x, y) = a.luminance() to b.luminance()
    return (maxOf(x, y) + 0.05f) / (min(x, y) + 0.05f)
}

/** [color] mixed with as little of [with] as it takes, starting at [least]. */
private fun mixed(color: Color, with: Color, least: Float, good: (Color) -> Boolean): Color =
    generateSequence(least) { it + 0.02f }.takeWhile { it < 1f }.map { lerp(color, with, it) }.firstOrNull(good) ?: with

/**
 * These colours with another accent. Whatever is chosen, texts on it stay
 * readable, and what is marked with it stands out from the background.
 */
internal fun ColorScheme.accented(accent: Color, dark: Boolean): ColorScheme {
    val container: Color
    val onContainer: Color
    val strong: Color
    if (dark) {
        strong = mixed(accent, Color.White, 0f) { contrast(it, surface) >= 5.5f && contrast(it, onPrimary) >= 5f }
        onContainer = lerp(strong, Color.White, 0.75f)
        val calm = mixed(strong, surface, 0.6f) { contrast(it, onContainer) >= 7f }
        container = if (contrast(calm, surface) >= 1.3f) calm else mixed(calm, Color.White, 0f) { contrast(it, surface) >= 1.3f }
    } else {
        strong = primary
        onContainer = primary
        val pale = mixed(accent, Color.White, 0.5f) { contrast(it, onContainer) >= 8f }
        // White on white wouldn't show.
        container = if (contrast(pale, surface) >= 1.2f) pale else mixed(pale, Color.Black, 0f) { contrast(it, surface) >= 1.2f }
    }
    return copy(
        primary = strong, primaryContainer = container, onPrimaryContainer = onContainer,
        secondaryContainer = container, onSecondaryContainer = onContainer,
    )
}

/** `#1a2B3c`, `1a2b3c` or `#abc`. */
internal fun colorFrom(text: String): Color? {
    val digits = text.trim().removePrefix("#")
    if (digits.any { it.digitToIntOrNull(16) == null }) return null
    val six = when (digits.length) {
        6 -> digits
        3 -> digits.map { "$it$it" }.joinToString("")
        else -> return null
    }
    return Color(0xFF000000 or six.toLong(16))
}

internal fun hex(color: Color) = "#%06X".format(color.toArgb() and 0xFFFFFF)

/** A few colours, and a wheel for all others. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun AccentChoice(accent: Color, onChoose: (Color) -> Unit) {
    var picking by rememberSaveable { mutableStateOf(false) }
    val own = Presets.none { it.first == accent }
    FlowRow(Modifier.padding(horizontal = 12.dp)) {
        for ((color, name) in Presets) {
            Dot(tr(name), color == accent, { onChoose(color) }, Modifier.background(color), contrast(color, Color.White) < 2.6f)
        }
        val rainbow = Brush.sweepGradient(Hues)
        val fill = if (own) Modifier.background(accent) else Modifier.background(rainbow)
        Dot(tr("Any colour"), own, { picking = true }, fill, own && contrast(accent, Color.White) < 2.6f)
    }
    if (picking) {
        ColorDialog(accent, onDismiss = { picking = false }) {
            picking = false
            onChoose(it)
        }
    }
}

@Composable
private fun Dot(name: String, chosen: Boolean, onClick: () -> Unit, fill: Modifier, isLight: Boolean) {
    Box(
        Modifier
            .size(52.dp)
            .selectable(chosen, role = Role.RadioButton, onClick = onClick)
            .semantics { contentDescription = name },
        Alignment.Center,
    ) {
        val ring = if (chosen) Modifier.border(2.dp, MaterialTheme.colorScheme.onSurface, CircleShape) else Modifier
        Box(ring.padding(4.dp).size(34.dp).clip(CircleShape).then(fill), Alignment.Center) {
            if (chosen) Icon(MathelierIcons.Check, null, tint = if (isLight) Color.Black else Color.White)
        }
    }
}

private val Hues = (0..6).map { Color.hsv(it * 60f % 360f, 1f, 1f) }

@Composable
private fun ColorDialog(start: Color, onDismiss: () -> Unit, onDone: (Color) -> Unit) {
    // What is typed counts as it is: the wheel would round it.
    var typed by rememberSaveable { mutableStateOf(hex(start)) }
    val color = colorFrom(typed)
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(tr("Accent colour")) },
        text = { ColorPicker(start, typed) { typed = it } },
        confirmButton = { TextButton(onClick = { color?.let(onDone) }, enabled = color != null) { Text("OK") } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(tr("Cancel")) } },
    )
}

/** A wheel, a slider for the brightness, and the code of the colour. */
@Composable
internal fun ColorPicker(start: Color, typed: String, onTyped: (String) -> Unit) {
    val first = FloatArray(3).also { android.graphics.Color.colorToHSV(start.toArgb(), it) }
    var hue by rememberSaveable { mutableFloatStateOf(first[0]) }
    var strength by rememberSaveable { mutableFloatStateOf(first[1]) }
    var light by rememberSaveable { mutableFloatStateOf(first[2]) }
    val color = colorFrom(typed)
    fun turned() = onTyped(hex(Color.hsv(hue, strength, light)))
    Column(
        Modifier.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Wheel(hue, strength, light) { h, s ->
            hue = h
            strength = s
            // Otherwise nothing would show after black.
            if (light < 0.2f) light = 1f
            turned()
        }
        Slider(
            light,
            {
                light = it
                turned()
            },
            Modifier.semantics { contentDescription = tr("Brightness") },
        )
        OutlinedTextField(
            typed,
            { new ->
                val text = new.take(7)
                onTyped(text)
                colorFrom(text)?.let {
                    val hsv = FloatArray(3)
                    android.graphics.Color.colorToHSV(it.toArgb(), hsv)
                    // Grey has no hue: keep the one on the wheel.
                    if (hsv[1] > 0f) hue = hsv[0]
                    strength = hsv[1]
                    light = hsv[2]
                }
            },
            Modifier.fillMaxWidth(),
            label = { Text(tr("Hex code")) },
            isError = color == null,
            supportingText = { Text(tr("Six digits from 0 to 9 and A to F, such as {0}", hex(Gold))) },
            singleLine = true,
            keyboardOptions = KeyboardOptions(
                capitalization = KeyboardCapitalization.Characters,
                autoCorrectEnabled = false,
                keyboardType = KeyboardType.Ascii,
            ),
        )
        Preview(color ?: start)
    }
}

/** Around the wheel is the hue, and outwards it gets stronger. */
@Composable
private fun Wheel(hue: Float, strength: Float, light: Float, onPick: (Float, Float) -> Unit) {
    Canvas(
        Modifier
            .widthIn(max = 220.dp)
            .fillMaxWidth()
            .aspectRatio(1f)
            .semantics { contentDescription = tr("Colour wheel") }
            .pointerInput(Unit) {
                val radius = size.width / 2f
                fun pick(at: Offset) {
                    val from = at - Offset(radius, radius)
                    val angle = atan2(from.y, from.x) * 180 / PI.toFloat()
                    onPick((angle + 360f) % 360f, (from.getDistance() / radius).coerceIn(0f, 1f))
                }
                awaitEachGesture {
                    val down = awaitFirstDown()
                    // Not a scroll of the dialog.
                    down.consume()
                    pick(down.position)
                    do {
                        val event = awaitPointerEvent()
                        event.changes.first().let {
                            pick(it.position)
                            it.consume()
                        }
                    } while (event.changes.any { it.pressed })
                }
            },
    ) {
        val radius = size.minDimension / 2
        drawCircle(Brush.sweepGradient(Hues))
        drawCircle(Brush.radialGradient(listOf(Color.White, Color.White.copy(alpha = 0f))))
        drawCircle(Color.Black.copy(alpha = 1f - light))
        val angle = hue * PI.toFloat() / 180
        val at = center + Offset(cos(angle), sin(angle)) * (strength * radius)
        drawCircle(Color.hsv(hue, strength, light), 10.dp.toPx(), at)
        drawCircle(Color.White, 10.dp.toPx(), at, style = Stroke(3.dp.toPx()))
        drawCircle(Color.Black, 12.dp.toPx(), at, style = Stroke(1.dp.toPx()))
    }
}

/** What the app makes of the colour, by day and by night. */
@Composable
private fun Preview(color: Color) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (dark in listOf(false, true)) {
            val scheme = schemeFor(color, dark)
            Row(
                Modifier.weight(1f).background(scheme.surface, RoundedCornerShape(12.dp))
                    .border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(12.dp)).padding(10.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
            ) {
                for ((back, front) in listOf(scheme.primaryContainer to scheme.onPrimaryContainer, scheme.primary to scheme.onPrimary)) {
                    Box(Modifier.background(back, RoundedCornerShape(8.dp)).padding(horizontal = 12.dp, vertical = 8.dp)) {
                        Text("x²", color = front)
                    }
                }
            }
        }
    }
}
