package com.danila.nimbo.ui.components

import com.danila.nimbo.shared.ui.nimboLens
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.danila.nimbo.R
import com.danila.nimbo.network.ProjectNewsClient
import com.danila.nimbo.shared.news.ProjectNews
import com.danila.nimbo.shared.news.ProjectNewsItem
import com.danila.nimbo.shared.news.ProjectNewsOrigin
import com.danila.nimbo.shared.news.ProjectNewsSnapshot
import com.danila.nimbo.ui.theme.LocalNebulaColors

private sealed interface ProjectNewsUiState {
    data object Loading : ProjectNewsUiState
    data object Failed : ProjectNewsUiState
    data class Ready(val snapshot: ProjectNewsSnapshot) : ProjectNewsUiState
}

/**
 * Секция «Новости проекта» для экрана About.
 *
 * Данные приходят из общего `ProjectNewsRepository`: свежий кэш отдаётся без
 * сети, ошибка сети показывает кэш или бандл-фолбэк. «Повторить» форсирует
 * обновление, пустой ответ API — это отдельное пустое состояние.
 */
@Composable
fun ProjectNewsSection(client: ProjectNewsClient, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val nebulaColors = LocalNebulaColors.current
    val title = stringResource(R.string.project_news_title)
    val errorLabel = stringResource(R.string.project_news_error)
    val retryLabel = stringResource(R.string.project_news_retry)
    val emptyLabel = stringResource(R.string.project_news_empty)
    val offlineLabel = stringResource(R.string.project_news_offline)
    val loadingLabel = stringResource(R.string.project_news_loading)
    var state by remember { mutableStateOf<ProjectNewsUiState>(ProjectNewsUiState.Loading) }
    var attempt by remember { mutableIntStateOf(0) }

    LaunchedEffect(attempt) {
        state = ProjectNewsUiState.Loading
        state = try {
            val snapshot = client.load(forceRefresh = attempt > 0)
            if (snapshot.failed) ProjectNewsUiState.Failed else ProjectNewsUiState.Ready(snapshot)
        } catch (_: Throwable) {
            ProjectNewsUiState.Failed
        }
    }

    Column(modifier = modifier.fillMaxWidth()) {
        Text(
            text = title,
            style = MaterialTheme.typography.labelMedium,
            color = nebulaColors.textSecondary,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(bottom = 8.dp, start = 4.dp)
        )
        GlassCard {
            Column(modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                when (val current = state) {
                    ProjectNewsUiState.Loading -> ProjectNewsSkeleton(loadingLabel)
                    ProjectNewsUiState.Failed -> Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            text = errorLabel,
                            style = MaterialTheme.typography.bodyMedium,
                            color = nebulaColors.textSecondary
                        )
                        TextButton(modifier = Modifier.nimboLens(androidx.compose.foundation.shape.CircleShape),
                            onClick = { attempt += 1 }) { Text(retryLabel) }
                    }

                    is ProjectNewsUiState.Ready -> {
                        val snapshot = current.snapshot
                        if (snapshot.items.isEmpty()) {
                            Text(
                                text = emptyLabel,
                                style = MaterialTheme.typography.bodyMedium,
                                color = nebulaColors.textTertiary,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 16.dp)
                            )
                        } else {
                            if (snapshot.origin == ProjectNewsOrigin.FALLBACK) {
                                Text(
                                    text = offlineLabel,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = nebulaColors.textTertiary,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)
                                )
                            }
                            snapshot.items.forEachIndexed { index, item ->
                                ProjectNewsRow(
                                    item = item,
                                    accent = nebulaColors.accent,
                                    onClick = { openRelease(context, item.url) }
                                )
                                if (index < snapshot.items.lastIndex) {
                                    HorizontalDivider(
                                        modifier = Modifier.padding(horizontal = 16.dp),
                                        color = nebulaColors.textTertiary.copy(alpha = 0.1f)
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ProjectNewsRow(item: ProjectNewsItem, accent: androidx.compose.ui.graphics.Color, onClick: () -> Unit) {
    val nebulaColors = LocalNebulaColors.current
    val openHint = stringResource(R.string.project_news_open_hint)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClickLabel = openHint, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = item.title,
                style = MaterialTheme.typography.bodyMedium,
                color = nebulaColors.textPrimary,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
            Spacer(Modifier.width(8.dp))
            Text(
                text = item.version,
                style = MaterialTheme.typography.bodySmall,
                color = nebulaColors.textTertiary
            )
        }
        if (item.summary.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                text = item.summary,
                style = MaterialTheme.typography.bodySmall,
                color = nebulaColors.textSecondary,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis
            )
        }
        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (item.prerelease) {
                Text(
                    text = stringResource(R.string.project_news_prerelease).uppercase(),
                    style = MaterialTheme.typography.labelSmall,
                    color = accent,
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .background(accent.copy(alpha = 0.12f))
                        .padding(horizontal = 6.dp, vertical = 1.dp)
                )
                Spacer(Modifier.width(8.dp))
            }
            Text(
                text = item.publishedAt.take(10),
                style = MaterialTheme.typography.labelSmall,
                color = nebulaColors.textTertiary
            )
        }
    }
}

@Composable
private fun ProjectNewsSkeleton(loadingLabel: String) {
    val nebulaColors = LocalNebulaColors.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .semantics { contentDescription = loadingLabel }
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        repeat(3) { index ->
            Spacer(
                modifier = Modifier
                    .fillMaxWidth(fraction = if (index == 2) 0.72f else if (index == 1) 0.9f else 1f)
                    .height(14.dp)
                    .clip(RoundedCornerShape(7.dp))
                    .background(nebulaColors.textTertiary.copy(alpha = 0.12f))
            )
            if (index < 2) Spacer(Modifier.height(10.dp))
        }
    }
}

private fun openRelease(context: Context, url: String) {
    if (!ProjectNews.isReleaseUrlAllowed(url)) return
    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
}
