package com.danila.nimbo.shared.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Keep the visible capsule compact and the entire header action easy to tap. */
@Composable
fun NimboSectionButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
    enabled: Boolean = true,
    accent: Color = NimboPalette.Accent,
    surface: Color = NimboPalette.Surface,
    textStyle: TextStyle = NimboBodyStyle.copy(color = NimboPalette.Text)
) {
    val interaction = remember { MutableInteractionSource() }
    val ink = if (enabled) textStyle.color else textStyle.color.copy(alpha = .55f)
    Box(
        modifier.sizeIn(minWidth = 48.dp, minHeight = 48.dp)
            .nimboPressFeedback(interaction)
            .clickable(interactionSource = interaction, indication = null,
                enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center
    ) {
        Row(
            Modifier.nimboLens(CircleShape, enabled = enabled).background(accent.copy(alpha = .12f).compositeOver(surface), CircleShape)
                .border(1.dp, accent.copy(alpha = .28f), CircleShape)
                .padding(start = 12.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            BasicText(label, Modifier.weight(1f, fill = false),
                style = textStyle.copy(color = ink, fontWeight = FontWeight.SemiBold,
                    fontSize = 13.sp, lineHeight = 18.sp, letterSpacing = 0.sp),
                maxLines = 1, overflow = TextOverflow.Ellipsis)
            Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp), tint = ink)
        }
    }
}
