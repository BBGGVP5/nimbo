from edit_helpers import *
p='app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt'
s=read(p); a=s.index('    val profiles by',s.index('private fun NimboSettingsScreen(')); b=s.index('@Composable\nprivate fun ColumnScope.GeneralSettingsSection',a)
s=s[:a]+'''    var section by rememberSaveable { mutableStateOf(-1) }
    androidx.activity.compose.BackHandler(enabled = section >= 0) { section = -1 }
    val title = when (section) {
        0 -> t("Общие", "General")
        1 -> t("Внешний вид", "Appearance")
        2 -> t("Пинг серверов", "Server ping")
        3 -> t("Обновления", "Updates")
        4 -> t("О приложении", "About")
        5 -> t("Подписки", "Subscriptions")
        6 -> t("Серверы", "Servers")
        7 -> t("Резервная копия", "Backup")
        else -> t("DNS и транспорт", "DNS and transport")
    }
    if (section >= 0) {
        androidx.compose.runtime.key(section) {
            NimboSubPageScaffold(title, onBack = { section = -1 }) {
                when (section) {
                    0 -> GeneralSettingsSection(preferencesManager)
                    1 -> ThemeSettingsSection(preferencesManager, onAppIconClick)
                    2 -> PingSettingsSection(preferencesManager, mainViewModel)
                    3 -> UpdatesSettingsContent()
                    4 -> AboutSettingsContent()
                    5 -> SubscriptionsSettingsSection(preferencesManager)
                    6 -> ServersSettingsSection(preferencesManager)
                    7 -> BackupSettingsSection(preferencesManager)
                    else -> AdvancedSettingsSection(preferencesManager)
                }
                Spacer(Modifier.height(LocalFloatingNavHeight.current))
            }
        }
        return
    }
    Column(Modifier.fillMaxSize().statusBarsPadding().verticalScroll(rememberScrollState())
        .padding(horizontal = 16.dp).padding(top = 20.dp, bottom = LocalFloatingNavHeight.current + 16.dp)) {
        Text(t("Настройки", "Settings"), style = MaterialTheme.typography.headlineMedium,
            color = LocalNebulaColors.current.textPrimary, modifier = Modifier.semantics { heading() })
        Text(t("Главное — рядом. Остальное — по необходимости.", "The essentials, close at hand."),
            style = MaterialTheme.typography.bodySmall, color = LocalNebulaColors.current.textSecondary,
            modifier = Modifier.padding(top = 6.dp, bottom = 24.dp))
        SettingsGroupLabel(t("ПОДКЛЮЧЕНИЕ", "CONNECTION"))
        SettingsCompactCard {
            SettingsRow(Icons.Default.Speed, t("Пинг серверов", "Server ping"), currentPingSettingsLabel(preferencesManager), { section = 2 })
            SettingsRow(Icons.Default.Route, t("Маршрутизация", "Routing"), t("Сайты, правила и исключения", "Sites, rules and exceptions"), onRoutingClick)
            SettingsRow(Icons.Default.Apps, t("Приложения", "Applications"), t("Какие приложения используют VPN", "Choose which apps use VPN"), onOpenAppAccess)
            SettingsRow(Icons.Default.Dns, t("DNS и транспорт", "DNS and transport"), t("DNS, TLS и параметры соединения", "DNS, TLS and connection parameters"), { section = 10 })
            SettingsRow(Icons.Default.PowerSettingsNew, t("Общие", "General"), t("Автоподключение, память и отклик", "Auto-connect, memory and haptics"), { section = 0 }, false)
        }
        Spacer(Modifier.height(20.dp))
        SettingsGroupLabel(t("ПРИЛОЖЕНИЕ", "APPLICATION"))
        SettingsCompactCard {
            SettingsRow(Icons.Default.Palette, t("Внешний вид", "Appearance"), t("Тема, цвет и доступность", "Theme, color and accessibility"), { section = 1 })
            SettingsRow(Icons.Default.SystemUpdate, t("Обновления", "Updates"), "Nimbo v${BuildConfig.VERSION_NAME}", onUpdatesClick)
            SettingsRow(Icons.Default.Language, t("Язык", "Language"), currentLanguageLabel(), onLanguageClick)
            SettingsRow(Icons.Default.Sync, t("Синхронизация", "Sync"), t("Ваши устройства", "Your devices"), onCrossSyncClick)
            SettingsRow(Icons.Default.Backup, t("Резервная копия", "Backup"), t("Экспорт и восстановление", "Export and restore"), { section = 7 }, false)
        }
        Spacer(Modifier.height(20.dp))
        SettingsGroupLabel(t("ПРОФИЛИ", "PROFILES"))
        SettingsCompactCard {
            SettingsRow(Icons.Default.Layers, t("Мои подписки", "My subscriptions"), null, onOpenSubscription)
            SettingsRow(Icons.Default.Refresh, t("Обновление подписок", "Subscription updates"), null, { section = 5 })
            SettingsRow(Icons.Default.Dns, t("Настройки серверов", "Server settings"), null, { section = 6 }, false)
        }
        Spacer(Modifier.height(20.dp))
        SettingsGroupLabel(t("ДИАГНОСТИКА", "DIAGNOSTICS"))
        SettingsCompactCard {
            SettingsRow(Icons.Default.ShowChart, t("Активность", "Activity"), t("Соединения и сетевой экран", "Connections and network shield"), onConnectionsClick)
            SettingsRow(Icons.Default.BarChart, t("Статистика", "Statistics"), null, onStatsClick)
            SettingsRow(Icons.Default.NetworkCheck, t("Проверка сети", "Network check"), null, onWhitelistClick)
            SettingsRow(Icons.Default.Article, t("Журнал", "Logs"), null, onLogsClick)
            SettingsRow(Icons.Default.Notifications, t("Уведомления", "Notifications"), null, onNotificationsClick)
            SettingsRow(Icons.Default.Key, t("ID подключения", "Connection ID"), null, onConnectionIdClick, false)
        }
        Spacer(Modifier.height(20.dp))
        SettingsCompactCard {
            SettingsRow(Icons.Default.Info, t("О приложении", "About"), "Nimbo v${BuildConfig.VERSION_NAME}", onAboutClick)
            SettingsRow(Icons.Default.Policy, t("Условия использования", "Terms of use"), null, onDisclaimerClick, false)
        }
    }
}

'''+s[b:]
# Common settings rows match preview icon tiles; no hard text cap at accessibility scale.
a=s.index('private fun SettingsRow('); b=s.index('/**',a)
s=s[:a]+'''private fun SettingsRow(icon: ImageVector, title: String, subtitle: String?, onClick: () -> Unit,
    showDivider: Boolean = true) {
    com.danila.nimbo.ui.components.SettingsNavigationItem(icon, title, subtitle.orEmpty(), onClick)
    if (showDivider) HorizontalDivider(color = LocalNebulaColors.current.divider)
}

'''+s[b:]
a=s.index('private fun SettingsToggleRow('); b=s.index('@Composable\nprivate fun SettingsHapticStrengthButton',a)
s=s[:a]+'''private fun SettingsToggleRow(title: String, subtitle: String?, checked: Boolean,
    onCheckedChange: (Boolean) -> Unit, showDivider: Boolean = true, icon: ImageVector? = null,
    enabled: Boolean = true) {
    com.danila.nimbo.ui.components.NetworkSettingsToggleRow(title, subtitle, checked,
        onCheckedChange, showDivider, icon, enabled)
}

'''+s[b:]
# Back and title occupy separate rows as in the preview detail pages.
a=s.index('internal fun NimboSubPageHeader('); b=s.index('@Composable\ninternal fun SubPageSectionHeader',a)
s=s[:a]+'''internal fun NimboSubPageHeader(title: String, subtitle: String? = null, onBack: () -> Unit,
    trailing: (@Composable () -> Unit)? = null) {
    val colors = LocalNebulaColors.current
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            TextButton(onBack, contentPadding = PaddingValues(horizontal = 0.dp)) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, null, Modifier.size(18.dp), tint = colors.textSecondary)
                Spacer(Modifier.width(8.dp))
                Text(t("Назад", "Back"), style = MaterialTheme.typography.bodySmall, color = colors.textSecondary)
            }
            Spacer(Modifier.weight(1f))
            trailing?.invoke()
        }
        Text(title, color = colors.textPrimary, style = MaterialTheme.typography.headlineMedium,
            modifier = Modifier.padding(top = 8.dp).semantics { heading() })
        if (!subtitle.isNullOrBlank()) Text(subtitle, color = colors.textSecondary,
            style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(top = 6.dp))
        Spacer(Modifier.height(12.dp))
    }
}

'''+s[b:]
write(p,s)
