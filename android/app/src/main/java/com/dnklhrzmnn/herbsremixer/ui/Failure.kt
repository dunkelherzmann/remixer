package com.dnklhrzmnn.herbsremixer.ui

import android.content.res.Resources
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.InvalidCode

/** A failure the app raises itself, worded from the phone's strings. */
open class Worded(private val words: Int, english: String) : IllegalStateException(english) {
    fun text(res: Resources): String = res.getString(words)
}

/**
 * A failure as a toast or snackbar says it, in the phone's language (RC9). Never the binding's `message`: it reads
 * "code=…, reason=…". A refusal the core words itself (InvalidCode.Other) and a file or network error
 * (Io, the system's own words, which also carry network failures) keep the core's words.
 */
fun failureText(e: Throwable, res: Resources): String = when (e) {
    is BackendException.Invalid -> invalidText(e.code, res) ?: e.reason
    is BackendException.Io -> e.reason
    is BackendException.NotFound -> res.getString(R.string.error_not_found)
    is BackendException.SplitPointsToCheck ->
        res.getQuantityString(R.plurals.error_points_to_check, e.count.toInt(), e.count.toInt())
    is Worded -> e.text(res)
    else -> e.message ?: e.toString()
}

/** The words for [code]; null for Other, whose words are the core's. */
fun invalidText(code: InvalidCode, res: Resources): String? = when (code) {
    InvalidCode.Other -> null
    is InvalidCode.NotAFile -> res.getString(R.string.error_not_a_file)
    InvalidCode.NotUtf8Path -> res.getString(R.string.error_not_utf8_path)
    InvalidCode.NothingToStart -> res.getString(R.string.error_nothing_to_start)
    InvalidCode.NotInImportList -> res.getString(R.string.error_not_in_import_list)
    InvalidCode.NotLongFile -> res.getString(R.string.error_not_long_file)
    InvalidCode.NoCueSheet -> res.getString(R.string.error_no_cue_sheet)
    InvalidCode.NothingToUndo -> res.getString(R.string.error_nothing_to_undo)
    InvalidCode.NothingToRedo -> res.getString(R.string.error_nothing_to_redo)
    is InvalidCode.Unreadable -> res.getString(R.string.error_unreadable, code.name)
    InvalidCode.ReleaseChanged -> res.getString(R.string.error_release_changed)
    InvalidCode.NothingPicked -> res.getString(R.string.error_nothing_picked)
    InvalidCode.AllSkipped -> res.getString(R.string.error_all_skipped)
    InvalidCode.NoAudioInFolder -> res.getString(R.string.error_no_audio_in_folder)
    InvalidCode.WaveformRange -> res.getString(R.string.error_waveform_range)
    InvalidCode.CutsChanged -> res.getString(R.string.error_cuts_changed)
    InvalidCode.NoQuietPoint -> res.getString(R.string.error_no_quiet_point)
    InvalidCode.AtLeastOneTrack -> res.getString(R.string.error_at_least_one_track)
    is InvalidCode.TracksMissing -> res.getString(
        R.string.error_tracks_missing,
        res.getQuantityString(R.plurals.error_tracks_found, code.found.toInt(), code.found.toInt()),
        res.getQuantityString(R.plurals.error_points_more, code.missing.toInt(), code.missing.toInt()),
    )
    InvalidCode.NoRelease -> res.getString(R.string.error_no_release)
    InvalidCode.PointOutside -> res.getString(R.string.error_point_outside)
    InvalidCode.PointTooClose -> res.getString(R.string.error_point_too_close)
    is InvalidCode.CueUnreadable -> res.getString(R.string.error_cue_unreadable, code.name)
    InvalidCode.CueTooBig -> res.getString(R.string.error_cue_too_big)
    InvalidCode.CuePickTogether -> res.getString(R.string.error_cue_pick_together)
    is InvalidCode.CuePickWithAudio -> res.getString(R.string.error_cue_pick_with_audio, code.name)
    InvalidCode.CuePickOnePair -> res.getString(R.string.error_cue_pick_one_pair)
    is InvalidCode.CueNoMatch -> res.getString(R.string.error_cue_no_match, code.name)
    is InvalidCode.CueManyMatches -> res.getString(R.string.error_cue_many_matches, code.name)
    InvalidCode.CueNoTracks -> res.getString(R.string.error_cue_no_tracks)
    InvalidCode.CueTimes -> res.getString(R.string.error_cue_times)
    InvalidCode.CueSetsTimes -> res.getString(R.string.error_cue_sets_times)
    InvalidCode.WritingStarted -> res.getString(R.string.error_writing_started)
    InvalidCode.TrackCountRange -> res.getString(R.string.error_track_count_range)
    InvalidCode.CutsOrder -> res.getString(R.string.error_cuts_order)
}
