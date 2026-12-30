package com.danila.nimbo.shared.ui

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PushPin
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun NimboStylePreviews(selected: String, onChange: (String) -> Unit) {
    val c = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for ((key, name) in listOf("classic" to "Nimbo", "glass" to "Жидкое стекло", "material" to "Material 3")) {
            val shape = RoundedCornerShape(16.dp)
            val chosen = selected == key
            Column(Modifier.weight(1f).border(if (chosen) 2.dp else 1.dp,
                if (chosen) c.primary else c.onSurface.copy(.16f), shape)
                .nimboLens(shape).selectable(chosen, role = Role.RadioButton, onClick = { onChange(key) })
                .padding(6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Canvas(Modifier.fillMaxWidth().height(80.dp)) {
                    val w = size.width
                    val h = size.height
                    val glass = key == "glass"
                    val material = key == "material"
                    val radius = CornerRadius(w * (if (material) .18f else .09f))
                    drawRoundRect(c.background, cornerRadius = CornerRadius(10.dp.toPx()))
                    if (glass) {
                        drawCircle(Color(0xff7bb3fe).copy(.54f), w*.20f, Offset(w*.30f,h*.31f))
                        drawCircle(Color(0xffc19bff).copy(.48f), w*.21f, Offset(w*.65f,h*.48f))
                    }
                    val surface = if (material) lerp(c.surface,c.primary,.20f) else lerp(c.surface,c.onSurface,.12f)
                    drawRoundRect(if (glass) surface.copy(.56f) else surface, Offset(.08f*w,.10f*h), Size(w*.84f,h*.55f), radius)
                    if (glass) drawRoundRect(Brush.linearGradient(listOf(Color.White.copy(.54f),Color.Transparent)),
                        Offset(.08f*w,.10f*h), Size(w*.84f,h*.55f), radius)
                    drawCircle(c.primary, w*.065f, Offset(w*.24f,h*.26f))
                    drawRoundRect(c.onSurface, Offset(.37f*w,h*.24f), Size(w*.38f,h*.04f),radius)
                    drawRoundRect(c.primary, Offset(w*.17f,h*.41f), Size(w*.66f,h*.14f),radius)
                    drawRoundRect(surface,Offset(w*.08f,h*.72f),Size(w*.84f,h*.2f),radius)
                    repeat(4) { drawCircle(c.onSurface.copy(if (it == 0) 1f else .36f), w*.036f, Offset((.2f+.2f*it)*w,h*.82f)) }
                }
                Text(name, Modifier.heightIn(min = 34.dp).padding(top = 4.dp), textAlign = TextAlign.Center,
                    color = if (chosen) c.primary else c.onSurface, fontWeight = FontWeight.SemiBold,
                    fontSize = 12.sp, lineHeight = 15.sp)
            }
        }
    }
}

internal fun toggleMenuToken(raw: String, screen: String, pin: Boolean): String {
    val token = (if (pin) "+" else "-") + screen
    val current = raw.split(',').filter { it.isNotBlank() }
    return (current.filter { it.drop(1) != screen } + if (token in current) emptyList() else listOf(token)).joinToString(",")
}

@Composable
fun NimboMenuEditor(preference: String, includeTools: Boolean = false, onChange: (String) -> Unit) {
    val c = MaterialTheme.colorScheme
    val tokens = preference.split(',')
    Column {
        Text(if (includeTools) "Закреплённые вкладки идут сразу за главной. Дополнительные разделы доступны в боковом меню iPad."
            else "Закреплённые вкладки идут сразу за главной. Скрытые можно вернуть здесь.",
            color = c.onSurface.copy(.7f), fontSize = 13.sp, lineHeight = 17.sp)
        NimboScreen.entries.filter { (it.inTabBar || includeTools) &&
            it != NimboScreen.HOME && it != NimboScreen.SETTINGS }.forEach { tab ->
            val pinned = "+" + tab.wireName in tokens
            val hidden = "-" + tab.wireName in tokens
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(tab.title, Modifier.weight(1f), color = c.onSurface.copy(if (hidden) .5f else 1f))
                IconToggleButton(pinned, { onChange(toggleMenuToken(preference, tab.wireName, true)) }, modifier = Modifier.nimboIconLens()) {
                    Icon(Icons.Filled.PushPin, if (pinned) "Открепить" else "Закрепить",
                        tint = if (pinned) c.primary else c.onSurface.copy(.42f))
                }
                IconButton({ onChange(toggleMenuToken(preference, tab.wireName, false)) }, modifier = Modifier.nimboIconLens()) {
                    Icon(if (hidden) Icons.Filled.VisibilityOff else Icons.Filled.Visibility,
                        if (hidden) "Показать" else "Скрыть", tint = c.onSurface.copy(if (hidden) .42f else 1f))
                }
            }
        }
        if (preference.isNotEmpty()) TextButton({ onChange("") }, modifier = Modifier.nimboLens(androidx.compose.foundation.shape.CircleShape)) { Text("Вернуть стандартное меню") }
    }
}
