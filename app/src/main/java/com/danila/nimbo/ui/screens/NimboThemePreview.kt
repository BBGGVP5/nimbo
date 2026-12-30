package com.danila.nimbo.ui.screens

import com.danila.nimbo.shared.ui.nimboLens
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.danila.nimbo.R
import com.danila.nimbo.shared.ui.NimboSeasonalTheme
import com.danila.nimbo.shared.ui.NimboSeasonalThemes
import com.danila.nimbo.ui.components.contrastingLabel
import com.danila.nimbo.ui.i18n.t
import com.danila.nimbo.ui.theme.LocalNebulaColors
import com.danila.nimbo.ui.theme.universalColorScheme

/** Color choices preview the same Home composition, not separate interface styles. */
@Composable
internal fun NimboThemePreviewGrid(
    selectedIndex: Int,
    accent: Color?,
    seasonalTheme: String = NimboSeasonalTheme.DEFAULT,
    onSelect: (Int) -> Unit
) {
    val systemDark = isSystemInDarkTheme()
    val labels = listOf(t("Системная", "System"), t("Светлая", "Light"), t("Тёмная", "Dark"), "OLED")
    BoxWithConstraints(Modifier.fillMaxWidth().selectableGroup()) {
        val columns = if (maxWidth >= 640.dp) 4 else if (maxWidth >= 280.dp) 2 else 1
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            (0..3).toList().chunked(columns).forEach { options ->
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    options.forEach { index ->
                        NimboThemePreviewOption(labels[index], index == selectedIndex,
                            dark = if (index == 0) systemDark else index != 1,
                            oled = index == 3, accent = accent, seasonalTheme = seasonalTheme,
                            onClick = { onSelect(index) },
                            modifier = Modifier.weight(1f).testTag("theme-preview-$index"))
                    }
                }
            }
        }
    }
}

/** Seasonal packs sit next to the light/dark choice and layer on top of it. */
@Composable
internal fun NimboSeasonalThemeChooser(selected: String, dark: Boolean, onSelect: (String) -> Unit) {
    Row(Modifier.fillMaxWidth().selectableGroup(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        listOf(
            Triple(NimboSeasonalTheme.DEFAULT, t("Стандартное", "Default"), null),
            Triple(NimboSeasonalTheme.NEW_YEAR, t("Новый год", "New Year"), NimboSeasonalThemes.palette(dark))
        ).forEach { (key, label, palette) ->
            val active = selected == key
            val outer = LocalNebulaColors.current
            Surface(
                onClick = { onSelect(key) },
                modifier = Modifier.weight(1f).semantics { this.selected = active; role = Role.RadioButton }
                    .testTag("seasonal-theme-$key").nimboLens(RoundedCornerShape(14.dp)),
                shape = RoundedCornerShape(14.dp), color = outer.panelFill,
                border = BorderStroke(if (active) 2.dp else 1.dp, if (active) outer.accent else outer.panelBorder)
            ) {
                Column(Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Box(Modifier.fillMaxWidth().heightIn(min = 58.dp).clip(RoundedCornerShape(9.dp))
                        .background(
                            palette?.let { androidx.compose.ui.graphics.Brush.verticalGradient(it.gradient) }
                                ?: androidx.compose.ui.graphics.Brush.verticalGradient(
                                    listOf(outer.surface, outer.background)
                                )
                        ), contentAlignment = Alignment.Center) {
                        if (palette != null) {
                            Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                repeat(3) { index ->
                                    Box(Modifier.size(7.dp).background(
                                        if (index % 2 == 0) palette.garland else palette.accentIce, CircleShape))
                                }
                            }
                        }
                    }
                    Row(Modifier.fillMaxWidth().heightIn(min = 30.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.labelLarge, color = outer.textPrimary)
                        if (active) Icon(Icons.Default.Check, null, Modifier.size(18.dp), tint = outer.accent)
                    }
                }
            }
        }
    }
}

@Composable
private fun NimboThemePreviewOption(label: String, selected: Boolean, dark: Boolean,
    oled: Boolean, accent: Color?, seasonalTheme: String, onClick: () -> Unit, modifier: Modifier) {
    val outer = LocalNebulaColors.current
    val preview = universalColorScheme(dark, accent, seasonalTheme)
    val canvas = if (oled) Color.Black else preview.background
    Surface(onClick, modifier.semantics { this.selected = selected; role = Role.RadioButton }
            .nimboLens(RoundedCornerShape(14.dp), interactive = false),
        shape = RoundedCornerShape(14.dp), color = outer.panelFill,
        border = BorderStroke(if (selected) 2.dp else 1.dp, if (selected) outer.accent else outer.panelBorder)) {
        Column(Modifier.padding(10.dp)) {
            Surface(color = canvas, shape = RoundedCornerShape(9.dp), modifier = Modifier.fillMaxWidth().heightIn(min = 124.dp).clearAndSetSemantics {}
                    .nimboLens(RoundedCornerShape(9.dp), interactive = false)) {
                Column(Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("nimbo", fontSize = 13.sp, lineHeight = 16.sp, fontWeight = FontWeight.Bold, color = preview.onBackground)
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                            Box(Modifier.fillMaxWidth(0.8f).height(5.dp).background(preview.onBackground, CircleShape))
                            Box(Modifier.fillMaxWidth(0.55f).height(4.dp).background(preview.onSurfaceVariant, CircleShape))
                        }
                        Box(Modifier.size(30.dp).background(preview.primary, CircleShape), contentAlignment = Alignment.Center) {
                            Icon(painterResource(R.drawable.nimbo_cloud), null, Modifier.size(18.dp), tint = contrastingLabel(preview.primary))
                        }
                    }
                    Row(Modifier.fillMaxWidth().background(preview.surface, RoundedCornerShape(6.dp)).padding(7.dp),
                        verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(12.dp).background(preview.surfaceVariant, RoundedCornerShape(4.dp)))
                        Spacer(Modifier.width(6.dp))
                        Box(Modifier.weight(1f).height(4.dp).background(preview.onSurfaceVariant, CircleShape))
                    }
                    Row(Modifier.fillMaxWidth().background(preview.surfaceVariant, CircleShape).padding(5.dp),
                        horizontalArrangement = Arrangement.SpaceAround) {
                        repeat(4) { index -> Box(Modifier.size(5.dp).background(if (index == 0) preview.primary else preview.onSurfaceVariant, CircleShape)) }
                    }
                }
            }
            Row(Modifier.fillMaxWidth().heightIn(min = 38.dp).padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(label, Modifier.weight(1f), style = MaterialTheme.typography.labelLarge, color = outer.textPrimary)
                if (selected) Icon(Icons.Default.Check, null, Modifier.size(18.dp), tint = outer.accent)
            }
        }
    }
}
