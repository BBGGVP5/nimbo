from pathlib import Path
root=Path('app/src/main/java/com/danila/nimbo')
s=(root/'ui/screens/NimboMiniApp.kt').read_text(encoding='utf-8')
home=s[s.index('private fun NimboHomeScreen('):s.index('private fun HomeWidgetsHeader(')]
assert 'NimboConnectionControl(' in home and 'HomeWidgetsHeader(' not in home and 'SessionTrafficBlocks(' not in home
assert 'formatDuration(connectedSeconds)' in home and 'preferencesManager.themeMode = if (colors.isLight) 2 else 1' in home
assert 'TextAlign.Center' in home
assert all(fixture not in home for fixture in ['00:24:18','12,8','NebulaGuard · VLESS'])
primitive=(root/'ui/components/UniversalPrimitives.kt').read_text(encoding='utf-8')
assert 'Modifier.size(132.dp)' in primitive and 'Modifier.size(118.dp)' in primitive
assert 'usesConnectedCloud(connected, connecting, disconnecting)' in primitive
assert 'home-speed-graph' in s and 'home-memory-graph' in s and 'fontSize = 30.sp' in s
assert s.count('if (samples.size < 2) return@Canvas') == 2
speed=s[s.index('private fun SpeedChartCanvas('):s.index('private fun SessionTrafficBlocks(')]
assert '0xFF5DD9A1' not in speed and 'colors.textSecondary' in speed
quota=(root/'ui/screens/SubscriptionDetailsDialog.kt').read_text(encoding='utf-8')
assert 'if (profile.totalTraffic > 0) LinearProgressIndicator' in quota
print('PASS source-only mobile contracts: centered unboxed control call, 132/118 geometry, true elapsed, real theme callback, no sample preview values, standalone plots and large metrics, no fabricated graph with fewer than two samples, conditional quota.')
print('NOT a rendered/pixel-parity test. Device rendering remains unverified.')
