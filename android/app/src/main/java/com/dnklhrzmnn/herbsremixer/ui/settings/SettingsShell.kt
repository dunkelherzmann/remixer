package com.dnklhrzmnn.herbsremixer.ui.settings

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Visibility
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.Id3Version
import com.dnklhrzmnn.herbsremixer.core.Language
import com.dnklhrzmnn.herbsremixer.core.Settings
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import kotlin.math.roundToInt

/** What Settings asks of the app around it. [save] returns false when the backend refused (and the screen said why). */
interface SettingsActions {
    fun save(settings: Settings): Boolean
    fun pickFolder()
    fun clearCache()
    fun back()
}

/** The sheet a tap on a setting that isn't a switch opens. */
enum class SettingsSheet { Language, Naming, SingleTracks, Id3, CoverSize, Padding, Threshold, MinSilence, BestMatch, MatchThreshold, ApiKey }

/** The two questions: turning click removal on, and Clear Cache…. */
enum class SettingsAsk { ClickRemoval, ClearCache }

/**
 * Settings (§12, design/settings.png): one scrolling page under a top bar with ←; section names in the accent, each
 * setting's name with its value under it, switches at the right; a tap on any other setting opens its sheet.
 * [phoneLanguage] is the language "Follow the phone" gives now. [sheetOpen], [asking] and [scrolledToEnd] are start
 * states for the pictures.
 */
@Composable
fun SettingsShell(
    settings: Settings,
    cacheBytes: Long,
    phoneLanguage: String,
    actions: SettingsActions,
    sheetOpen: SettingsSheet? = null,
    asking: SettingsAsk? = null,
    scrolledToEnd: Boolean = false,
) {
    val scheme = MaterialTheme.colorScheme
    var sheet by rememberSaveable { mutableStateOf(sheetOpen) }
    var ask by rememberSaveable { mutableStateOf(asking) }
    val scroll = remember { ScrollState(if (scrolledToEnd) Int.MAX_VALUE else 0) }
    val locale = LocalConfiguration.current.locales[0]
    fun save(s: Settings) = actions.save(s)

    // A Surface, so the top bar's icon takes the scheme's text colour in dark as in light.
    Surface(Modifier.fillMaxSize(), color = scheme.background) { Column(Modifier.fillMaxSize()) {
        TopBar(actions::back)
        Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(scroll).navigationBarsPadding().padding(bottom = 16.dp)) {
            Setting(
                stringResource(R.string.settings_language),
                when (settings.language) {
                    Language.FOLLOW_PHONE -> stringResource(R.string.settings_language_follow, phoneLanguage)
                    Language.ENGLISH -> stringResource(R.string.settings_english)
                    Language.SPANISH -> stringResource(R.string.settings_spanish)
                },
            ) { sheet = SettingsSheet.Language }

            Section(R.string.settings_files)
            Setting(stringResource(R.string.settings_output), folderName(settings.outputFolder)) { actions.pickFolder() }
            Setting(stringResource(R.string.settings_naming), settings.fileNaming) { sheet = SettingsSheet.Naming }
            Setting(
                stringResource(R.string.settings_single),
                stringResource(if (settings.tagInPlace) R.string.settings_single_in_place else R.string.settings_single_copies),
            ) { sheet = SettingsSheet.SingleTracks }
            Setting(stringResource(R.string.settings_id3), id3Name(settings.id3Version)) { sheet = SettingsSheet.Id3 }

            Section(R.string.settings_cover_art)
            Setting(stringResource(R.string.settings_cover_size), coverName(settings.coverSize)) { sheet = SettingsSheet.CoverSize }
            SwitchSetting(stringResource(R.string.settings_cover_jpg), stringResource(R.string.settings_cover_jpg_line), settings.saveCoverJpg) {
                save(settings.copy(saveCoverJpg = it))
            }

            Section(R.string.settings_splitting)
            SwitchSetting(stringResource(R.string.settings_trim), stringResource(R.string.settings_trim_line), settings.trimSilence) {
                save(settings.copy(trimSilence = it))
            }
            Setting(
                stringResource(R.string.settings_padding),
                stringResource(R.string.settings_padding_value, seconds(settings.paddingMs.toInt(), locale)),
            ) { sheet = SettingsSheet.Padding }
            Setting(
                stringResource(R.string.settings_threshold),
                stringResource(R.string.settings_db, decibels(settings.silenceThresholdDb.toInt())),
            ) { sheet = SettingsSheet.Threshold }
            Setting(
                stringResource(R.string.settings_min_silence),
                stringResource(R.string.settings_s, seconds(settings.minSilenceMs.toInt(), locale)),
            ) { sheet = SettingsSheet.MinSilence }

            Section(R.string.settings_matching)
            SplitSetting(
                stringResource(R.string.settings_best),
                stringResource(R.string.settings_best_value, settings.bestMatchLevel.toInt(), settings.bestMatchLead.toInt()),
                settings.autoBestMatch,
                onOpen = { sheet = SettingsSheet.BestMatch },
                onSwitch = { save(settings.copy(autoBestMatch = it)) },
            )
            Setting(
                stringResource(R.string.settings_match_threshold),
                stringResource(R.string.settings_match_value, settings.matchThreshold.toInt()),
            ) { sheet = SettingsSheet.MatchThreshold }

            Section(R.string.settings_vinyl)
            SwitchSetting(stringResource(R.string.settings_clicks), stringResource(R.string.settings_clicks_line), settings.clickRemoval) {
                if (it) ask = SettingsAsk.ClickRemoval else save(settings.copy(clickRemoval = false))
            }

            Section(R.string.settings_lookups)
            SwitchSetting(stringResource(R.string.settings_wifi), stringResource(R.string.settings_wifi_line), settings.wifiOnly) {
                save(settings.copy(wifiOnly = it))
            }
            SwitchSetting(stringResource(R.string.settings_lyrics), stringResource(R.string.settings_lyrics_line), settings.lyricsLookup) {
                save(settings.copy(lyricsLookup = it))
            }
            val mb = megabytes(cacheBytes)
            Setting(
                stringResource(R.string.settings_cache),
                if (mb == 0L) stringResource(R.string.settings_cache_empty) else stringResource(R.string.settings_cache_value, mb.toInt()),
                enabled = mb > 0,
            ) { ask = SettingsAsk.ClearCache }

            Section(R.string.settings_acoustid)
            Setting(
                stringResource(R.string.settings_key),
                // The key itself is never shown here, nor anywhere but its own masked field.
                stringResource(if (settings.acoustidApiKey == null) R.string.settings_key_none else R.string.settings_key_own),
            ) { sheet = SettingsSheet.ApiKey }
        }
    } }

    val close = { sheet = null }
    fun saveAndClose(s: Settings) { if (save(s)) sheet = null }
    when (sheet) {
        null -> {}
        SettingsSheet.Language -> ChoiceSheet(
            stringResource(R.string.settings_language),
            listOf(
                stringResource(R.string.settings_language_follow, phoneLanguage) to null,
                stringResource(R.string.settings_english) to null,
                stringResource(R.string.settings_spanish) to null,
            ),
            Language.entries.indexOf(settings.language), close,
        ) { saveAndClose(settings.copy(language = Language.entries[it])) }
        SettingsSheet.SingleTracks -> ChoiceSheet(
            stringResource(R.string.settings_single),
            listOf(stringResource(R.string.settings_single_copies) to null, stringResource(R.string.settings_single_in_place) to null),
            if (settings.tagInPlace) 1 else 0, close,
        ) { saveAndClose(settings.copy(tagInPlace = it == 1)) }
        SettingsSheet.Id3 -> ChoiceSheet(
            stringResource(R.string.settings_id3),
            listOf(
                stringResource(R.string.settings_id3_24) to stringResource(R.string.settings_id3_24_line),
                stringResource(R.string.settings_id3_23) to stringResource(R.string.settings_id3_23_line),
            ),
            Id3Version.entries.indexOf(settings.id3Version), close,
        ) { saveAndClose(settings.copy(id3Version = Id3Version.entries[it])) }
        SettingsSheet.CoverSize -> ChoiceSheet(
            stringResource(R.string.settings_cover_size),
            CoverSize.entries.map { coverName(it) to null },
            CoverSize.entries.indexOf(settings.coverSize), close,
        ) { saveAndClose(settings.copy(coverSize = CoverSize.entries[it])) }
        SettingsSheet.Padding -> SliderSheet(
            stringResource(R.string.settings_padding),
            listOf(Dial(null, settings.paddingMs.toFloat(), 0f, 5000f, 100f, short = { stringResource(R.string.settings_s, seconds(it.roundToInt(), locale)) })),
            close,
        ) { saveAndClose(settings.copy(paddingMs = it[0].roundToInt().toUInt())) }
        SettingsSheet.Threshold -> SliderSheet(
            stringResource(R.string.settings_threshold),
            listOf(Dial(null, settings.silenceThresholdDb.toFloat(), -90f, -20f, 1f, short = { stringResource(R.string.settings_db, decibels(it.roundToInt())) })),
            close,
        ) { saveAndClose(settings.copy(silenceThresholdDb = it[0].roundToInt().toShort())) }
        SettingsSheet.MinSilence -> SliderSheet(
            stringResource(R.string.settings_min_silence),
            listOf(Dial(null, settings.minSilenceMs.toFloat(), 200f, 10_000f, 100f, short = { stringResource(R.string.settings_s, seconds(it.roundToInt(), locale)) })),
            close,
        ) { saveAndClose(settings.copy(minSilenceMs = it[0].roundToInt().toUInt())) }
        SettingsSheet.BestMatch -> SliderSheet(
            stringResource(R.string.settings_best),
            listOf(
                Dial(stringResource(R.string.settings_best_level), settings.bestMatchLevel.toFloat(), 50f, 99f, 1f),
                Dial(stringResource(R.string.settings_best_lead), settings.bestMatchLead.toFloat(), 0f, 50f, 1f),
            ),
            close,
        ) { saveAndClose(settings.copy(bestMatchLevel = it[0].roundToInt().toUByte(), bestMatchLead = it[1].roundToInt().toUByte())) }
        SettingsSheet.MatchThreshold -> SliderSheet(
            stringResource(R.string.settings_match_threshold),
            listOf(Dial(null, settings.matchThreshold.toFloat(), 0f, 100f, 1f)),
            close,
        ) { saveAndClose(settings.copy(matchThreshold = it[0].roundToInt().toUByte())) }
        SettingsSheet.Naming -> {
            val noTitle = stringResource(R.string.settings_naming_no_title)
            val outside = stringResource(R.string.settings_naming_outside)
            TextSheet(
                stringResource(R.string.settings_naming), stringResource(R.string.settings_naming_field), settings.fileNaming, stringResource(R.string.settings_naming_help),
                masked = false, check = {
                    when (namingProblem(it.trim())) { NamingProblem.NoTitle -> noTitle; NamingProblem.Outside -> outside; null -> null }
                },
                clearLabel = null, onDismiss = close, onClear = {},
            ) { saveAndClose(settings.copy(fileNaming = it.trim())) }
        }
        SettingsSheet.ApiKey -> {
            val bad = stringResource(R.string.settings_key_bad)
            TextSheet(
                stringResource(R.string.settings_key_field), stringResource(R.string.settings_key), settings.acoustidApiKey.orEmpty(), stringResource(R.string.settings_key_help),
                masked = true, check = { if (it.isEmpty() || keyIsValid(it.trim())) null else bad },
                clearLabel = if (settings.acoustidApiKey != null) stringResource(R.string.settings_key_app) else null,
                onDismiss = close, onClear = { saveAndClose(settings.copy(acoustidApiKey = null)) },
            ) { saveAndClose(settings.copy(acoustidApiKey = it.trim().ifEmpty { null })) }
        }
    }

    when (ask) {
        null -> {}
        SettingsAsk.ClickRemoval -> Question(
            stringResource(R.string.settings_clicks_ask), stringResource(R.string.settings_clicks_body),
            stringResource(R.string.settings_clicks_yes), onCancel = { ask = null },
        ) { save(settings.copy(clickRemoval = true)); ask = null }
        SettingsAsk.ClearCache -> Question(
            stringResource(R.string.settings_cache_ask),
            stringResource(R.string.settings_cache_body),
            stringResource(R.string.settings_cache_yes), onCancel = { ask = null },
        ) { actions.clearCache(); ask = null }
    }
}

@Composable
private fun id3Name(v: Id3Version) = stringResource(if (v == Id3Version.V24) R.string.settings_id3_24 else R.string.settings_id3_23)

@Composable
private fun coverName(size: CoverSize) = when (size) {
    CoverSize.PX250 -> stringResource(R.string.settings_cover_px, 250)
    CoverSize.PX500 -> stringResource(R.string.settings_cover_px, 500)
    CoverSize.PX1200 -> stringResource(R.string.settings_cover_px, 1200)
    CoverSize.ORIGINAL -> stringResource(R.string.settings_cover_original)
}

// ---- the top bar and the rows

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Tip(name: String, does: String, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(),
        tooltip = {
            PlainTooltip(maxWidth = 300.dp) {
                Column(Modifier.padding(vertical = 2.dp)) {
                    Text(name, fontWeight = FontWeight.Bold)
                    Text(does)
                }
            }
        },
        state = rememberTooltipState(),
    ) { content() }
}

@Composable
private fun BarIcon(icon: ImageVector, name: String, does: String, onClick: () -> Unit) {
    Tip(name, does) {
        IconButton(onClick = onClick, modifier = Modifier.size(48.dp)) { Icon(icon, contentDescription = name) }
    }
}

@Composable
private fun TopBar(onBack: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 64.dp).padding(horizontal = 4.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BarIcon(Icons.AutoMirrored.Outlined.ArrowBack, stringResource(R.string.settings_back), stringResource(R.string.settings_back_tip), onBack)
        Text(
            stringResource(R.string.settings_title), fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface,
            modifier = Modifier.padding(start = 8.dp).semantics { heading() },
        )
    }
}

@Composable
private fun Section(name: Int) {
    Text(
        // The scheme's primary (accfill), not the link blue: 4.5:1 on white for 14 sp text.
        stringResource(name), fontSize = 14.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 4.dp).semantics { heading() },
    )
}

@Composable
private fun Words(name: String, value: String, enabled: Boolean = true, modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    Column(modifier.padding(vertical = 10.dp)) {
        Text(name, fontSize = 16.sp, color = if (enabled) scheme.onSurface else Remixer.colors.faint)
        // Balanced breaks: a wrapped summary never leaves one short word alone on its last line.
        Text(
            value, fontSize = 14.sp, lineHeight = 20.sp, color = if (enabled) scheme.onSurfaceVariant else Remixer.colors.faint,
            style = LocalTextStyle.current.copy(lineBreak = LineBreak.Heading),
        )
    }
}

@Composable
private fun Setting(name: String, value: String, enabled: Boolean = true, onClick: () -> Unit) {
    Box(Modifier.fillMaxWidth().heightIn(min = 64.dp).clickable(enabled = enabled, onClick = onClick).padding(horizontal = 20.dp)) {
        Words(name, value, enabled, Modifier.align(Alignment.CenterStart))
    }
}

@Composable
private fun SettingSwitch(on: Boolean) {
    val ink = MaterialTheme.colorScheme.onSurfaceVariant
    Switch(on, onCheckedChange = null, colors = SwitchDefaults.colors(
        uncheckedThumbColor = ink, uncheckedBorderColor = ink,
    ))
}

@Composable
private fun SwitchSetting(name: String, value: String, on: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 64.dp).toggleable(on, role = Role.Switch, onValueChange = onChange)
            .padding(start = 20.dp, end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Words(name, value, modifier = Modifier.weight(1f).padding(end = 16.dp))
        SettingSwitch(on)
    }
}

/** Use the best match automatically: the words open the level's sheet, the switch turns it on or off. */
@Composable
private fun SplitSetting(name: String, value: String, on: Boolean, onOpen: () -> Unit, onSwitch: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().heightIn(min = 64.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f).heightIn(min = 64.dp).clickable(onClick = onOpen).padding(start = 20.dp, end = 12.dp)) {
            Words(name, value, modifier = Modifier.align(Alignment.CenterStart))
        }
        Box(Modifier.width(1.dp).height(32.dp).background(MaterialTheme.colorScheme.outlineVariant))
        Box(
            Modifier.heightIn(min = 64.dp).toggleable(on, role = Role.Switch, onValueChange = onSwitch)
                .semantics { contentDescription = name }
                .padding(start = 12.dp, end = 16.dp),
            contentAlignment = Alignment.Center,
        ) { SettingSwitch(on) }
    }
}

// ---- the sheets

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Sheet(title: String, onDismiss: () -> Unit, content: @Composable () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = scheme.background,
    ) {
        Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(start = 20.dp, end = 20.dp, bottom = 16.dp)) {
            Text(title, fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface, modifier = Modifier.padding(bottom = 8.dp))
            content()
        }
    }
}

@Composable
private fun Buttons(onCancel: () -> Unit, confirm: String, enabled: Boolean = true, extra: (@Composable () -> Unit)? = null, onConfirm: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.End)) {
        extra?.let { it(); Spacer(Modifier.weight(1f)) }
        TextButton(onClick = onCancel, modifier = Modifier.heightIn(min = 48.dp)) {
            Text(stringResource(R.string.settings_cancel), fontWeight = FontWeight.Bold)
        }
        Button(onClick = onConfirm, enabled = enabled, modifier = Modifier.heightIn(min = 48.dp)) {
            Text(confirm, fontWeight = FontWeight.Bold)
        }
    }
}

/** A list of choices: a tap picks one, saves it and closes the sheet. */
@Composable
private fun ChoiceSheet(title: String, choices: List<Pair<String, String?>>, picked: Int, onDismiss: () -> Unit, onPick: (Int) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Sheet(title, onDismiss) {
        choices.forEachIndexed { i, (name, line) ->
            Row(
                Modifier.fillMaxWidth().heightIn(min = 56.dp).selectable(i == picked, role = Role.RadioButton) { onPick(i) },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RadioButton(i == picked, null, Modifier.size(48.dp))
                Column(Modifier.padding(start = 4.dp)) {
                    Text(name, fontSize = 16.sp, color = scheme.onSurface)
                    line?.let { Text(it, fontSize = 13.sp, color = scheme.onSurfaceVariant) }
                }
            }
        }
    }
}

/** One slider in a sheet: its name (or none), where it starts, its range, the step it snaps to, and its value as it shows.
 *  No tick marks: at 50 to 100 steps they read as a dotted line. */
private class Dial(
    val name: String?, val start: Float, val from: Float, val to: Float, val step: Float,
    /** The value alone, at the right of its line and at the slider's two ends ("0.3 s", "−50 dB", "85"). */
    val short: @Composable (Float) -> String = { it.roundToInt().toString() },
)

@Composable
private fun SliderSheet(title: String, dials: List<Dial>, onDismiss: () -> Unit, onSave: (List<Float>) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val values = dials.map { d -> remember { mutableFloatStateOf(d.start.coerceIn(d.from, d.to)) } }
    Sheet(title, onDismiss) {
        dials.forEachIndexed { i, d ->
            val v = values[i]
            // As the Detect Silence sheet (design/sheets.png): the name at the left, the value at the right, the ends under.
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(d.name ?: title, fontSize = 15.sp, color = scheme.onSurface, modifier = Modifier.weight(1f))
                Text(d.short(v.floatValue), fontSize = 15.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface,
                    modifier = Modifier.padding(start = 12.dp))
            }
            val label = d.name ?: title
            Slider(
                value = v.floatValue, valueRange = d.from..d.to,
                onValueChange = { v.floatValue = (Math.round(it / d.step) * d.step).coerceIn(d.from, d.to) },
                modifier = Modifier.semantics { contentDescription = label },
            )
            Row(Modifier.fillMaxWidth()) {
                Text(d.short(d.from), fontSize = 12.sp, color = scheme.onSurfaceVariant, modifier = Modifier.weight(1f))
                Text(d.short(d.to), fontSize = 12.sp, color = scheme.onSurfaceVariant)
            }
        }
        Buttons(onDismiss, stringResource(R.string.settings_save)) { onSave(values.map { it.floatValue }) }
    }
}

/** A text field: the file naming pattern, or the AcoustID key (masked until asked to show it). */
@Composable
private fun TextSheet(
    title: String, label: String, start: String, help: String, masked: Boolean, check: (String) -> String?,
    clearLabel: String?, onDismiss: () -> Unit, onClear: () -> Unit, onSave: (String) -> Unit,
) {
    var text by remember { mutableStateOf(start) }
    var shown by remember { mutableStateOf(false) }
    val problem = check(text)
    Sheet(title, onDismiss) {
        OutlinedTextField(
            // No line breaks or other control characters: Enter would put one into a file name.
            value = text, onValueChange = { new -> text = new.filterNot { it.isISOControl() } }, singleLine = masked, maxLines = if (masked) 1 else 3, modifier = Modifier.fillMaxWidth(),
            isError = problem != null,
            label = { Text(label) },
            supportingText = { Text(problem ?: help) },
            visualTransformation = if (masked && !shown) PasswordVisualTransformation() else VisualTransformation.None,
            keyboardOptions = if (masked) {
                KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Password)
            } else KeyboardOptions.Default,
            trailingIcon = if (masked) {
                {
                    val name = stringResource(if (shown) R.string.settings_key_hide else R.string.settings_key_show)
                    IconButton(onClick = { shown = !shown }, modifier = Modifier.size(48.dp)) {
                        Icon(if (shown) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility, contentDescription = name)
                    }
                }
            } else null,
        )
        Buttons(
            onDismiss, stringResource(R.string.settings_save), enabled = problem == null,
            extra = clearLabel?.let { label -> { TextButton(onClick = onClear, modifier = Modifier.heightIn(min = 48.dp)) { Text(label, fontWeight = FontWeight.Bold) } } },
        ) { onSave(text) }
    }
}

// ---- the questions

/** A question near the top, Cancel first and the action filled (as the other screens ask). */
@Composable
private fun Question(title: String, body: String, yes: String, onCancel: () -> Unit, onConfirm: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Dialog(onDismissRequest = onCancel, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Box(
            Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null, onClick = onCancel),
            contentAlignment = Alignment.TopCenter,
        ) {
            Surface(
                shape = RoundedCornerShape(28.dp),
                color = scheme.surfaceContainerHigh,
                modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 120.dp).fillMaxWidth()
                    .clickable(remember { MutableInteractionSource() }, null) {},
            ) {
                Column(Modifier.padding(start = 24.dp, end = 24.dp, top = 24.dp, bottom = 20.dp)) {
                    Text(title, fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
                    Spacer(Modifier.height(14.dp))
                    Text(body, fontSize = 15.sp, lineHeight = 22.sp, color = scheme.onSurfaceVariant)
                    Buttons(onCancel, yes, onConfirm = onConfirm)
                }
            }
        }
    }
}
