package dev.quire.ui

import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** Line icons on a 24 by 24 grid. */
object QuireIcons {
    private fun icon(name: String, path: String, filled: Boolean = false): ImageVector =
        ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).addPath(
            pathData = addPathNodes(path),
            fill = if (filled) SolidColor(Color.Black) else null,
            stroke = SolidColor(Color.Black),
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ).build()

    val Undo = icon("Undo", "M8 4.5L4 8.5L8 12.5M4 8.5H14A5.5 5.5 0 0 1 14 19.5H8")
    val Copy = icon("Copy", "M9 9H19V20H9ZM15 9V4H5V15H9")
    val Paste = icon("Paste", "M9 5H6V20H18V5H15M9 3.5H15V7H9ZM9.5 11.5H14.5M9.5 15.5H14.5")
    val Delete = icon("Delete", "M4 7H20M9 7V4H15V7M6 7L7 20H17L18 7M10 11V16M14 11V16")
    val Close = icon("Close", "M7 7L17 17M17 7L7 17")
    val Left = icon("Left", "M14.5 5.5L8 12L14.5 18.5")
    val Right = icon("Right", "M9.5 5.5L16 12L9.5 18.5")
    val Up = icon("Up", "M5.5 14.5L12 8L18.5 14.5")
    val Down = icon("Down", "M5.5 9.5L12 16L18.5 9.5")
    val Backspace = icon("Backspace", "M9 5H21V19H9L3 12ZM12.5 9.5L17.5 14.5M17.5 9.5L12.5 14.5")
    val Keyboard = icon(
        "Keyboard",
        "M3 6H21V18H3ZM7 10H7.01M10.5 10H10.51M14 10H14.01M17.5 10H17.51M8 14.2H16",
    )
    val HideKeyboard = icon(
        "HideKeyboard",
        "M3 4H21V15H3ZM7 7.8H7.01M10.5 7.8H10.51M14 7.8H14.01M17.5 7.8H17.51M8 11.5H16M9 18.5L12 21.2L15 18.5",
    )
    val Enter = icon("Enter", "M20 5V13H4.5M9 8.5L4.5 13L9 17.5")
    val Stop = icon("Stop", "M7 7H17V17H7Z", filled = true)
    val Plot = icon("Plot", "M4 4V20H20M7.5 15.5C10.5 15.5 10.5 8.5 13.5 8.5C16 8.5 15.5 12 19.5 6")
    val Cube = icon("Cube", "M12 3L20 7.5V16.5L12 21L4 16.5V7.5ZM4 7.5L12 12L20 7.5M12 12V21")
    val Bars = icon("Bars", "M4 20H20M7.5 16V12M12 16V5M16.5 16V9")
    val FitHeight = icon("FitHeight", "M5 3.5H19M5 20.5H19M12 7V17M9 10L12 7L15 10M9 14L12 17L15 14")
    val Recenter = icon(
        "Recenter",
        "M12 3V6.5M12 17.5V21M3 12H6.5M17.5 12H21M12 8.5A3.5 3.5 0 1 0 12 15.5A3.5 3.5 0 1 0 12 8.5",
    )
    private const val EYE =
        "M2.5 12C6 5.8 18 5.8 21.5 12C18 18.2 6 18.2 2.5 12ZM12 9.4A2.6 2.6 0 1 0 12 14.6A2.6 2.6 0 1 0 12 9.4"
    val Shown = icon("Shown", EYE)
    val Hidden = icon("Hidden", EYE + "M4.5 3.5L19.5 20.5")
    val Back = icon("Back", "M20 12H4.5M10.5 6L4.5 12L10.5 18")
    val Next = icon("Next", "M12 4V19.5M6 13.5L12 19.5L18 13.5")
}

/** An icon button. Its name is read aloud, and shown when it is held. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun IconAction(
    icon: ImageVector,
    name: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    tint: Color? = null,
) {
    Named(name, modifier) {
        IconButton(onClick = onClick, enabled = enabled) {
            Icon(icon, name, tint = tint ?: LocalContentColor.current)
        }
    }
}

/** Shows [name] when [content] is held. */
@OptIn(ExperimentalMaterial3Api::class)
@Suppress("DEPRECATION") // The successor is not in this version of the library yet.
@Composable
fun Named(name: String, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(name) } },
        state = rememberTooltipState(),
        modifier = modifier,
        content = content,
    )
}

@Composable
fun SmallIcon(icon: ImageVector, name: String?) = Icon(icon, name, Modifier.size(20.dp))
