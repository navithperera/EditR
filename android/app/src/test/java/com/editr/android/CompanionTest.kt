package com.editr.android

import com.editr.android.data.Computer
import com.editr.android.net.pairingNumber
import com.editr.android.ui.Block
import com.editr.android.ui.PairLink
import com.editr.android.ui.PhoneLive
import com.editr.android.data.DeviceSettings
import com.editr.android.ui.describeTag
import com.editr.android.ui.parseNote
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.assertFalse
import org.junit.Test

class CompanionTest {
    /** Solo's mode and effort slider come from the Mac; a Mac from before Solo sends council alone. */
    @Test
    fun readsChatModes() {
        val solo = com.editr.android.data.ChatSummary.from(
            org.json.JSONObject(
                """{"id":"a","title":"T","council":false,"mode":"solo","solo":"Claude Haiku","level":0,
                "levels":[{"name":"Claude Haiku","effort":"","word":"Fast"},{"name":"Claude Opus","effort":"max","word":"Max"}]}""",
            ),
        )
        assertTrue(solo.isSolo)
        assertEquals(0, solo.level)
        assertEquals(listOf("Claude Haiku", "Claude Opus"), solo.levels.map { it.name })
        assertEquals("max", solo.levels[1].effort)
        val old = com.editr.android.data.ChatSummary.from(org.json.JSONObject("""{"id":"b","title":"T","council":true}"""))
        assertEquals("council", old.mode)
        assertNull(old.level)
        assertTrue(old.levels.isEmpty())
        val off = com.editr.android.data.ChatSummary.from(org.json.JSONObject("""{"id":"c","title":"T","mode":"solo","level":null}"""))
        assertNull(off.level)
    }

    /** The chat list leaves out untouched chats and lists an open saved chat once; Go Live is in Settings. */
    @Test
    fun readsChatListFlags() {
        val open = com.editr.android.data.ChatSummary.from(
            org.json.JSONObject("""{"id":"a","title":"T","saved":true,"savedId":"s1","untouched":false}"""),
        )
        assertTrue(open.saved)
        assertEquals("s1", open.savedId)
        assertTrue(!open.untouched)
        val fresh = com.editr.android.data.ChatSummary.from(org.json.JSONObject("""{"id":"b","title":"New chat","untouched":true}"""))
        assertTrue(fresh.untouched)
        assertEquals("", fresh.savedId)
        // A Mac from before these fields lists every chat as before.
        val older = com.editr.android.data.ChatSummary.from(org.json.JSONObject("""{"id":"c","title":"T"}"""))
        assertTrue(!older.untouched && !older.saved)
        assertTrue(com.editr.android.data.SavedChat("1", "Morning", "Go Live", "").isGoLive)
        assertTrue(com.editr.android.data.SavedChat("2", "Hands-free", "", "").isGoLive)
        assertTrue(!com.editr.android.data.SavedChat("3", "Hands-free", "Work", "").isGoLive)
    }

    /** The Mac shows the same number: CompanionServer.pairingNumber hashes the same text. */
    @Test
    fun pairingNumberMatchesTheMac() {
        assertEquals("134459", pairingNumber("aa".repeat(32), "bb".repeat(32)))
        assertEquals(
            "853878",
            pairingNumber(
                "d26c01ddf5e0c6323cd721f3b767bc18c0e2451c9d6acb4cebc7d6dd09b3577d",
                "c3fd84ce3b5c195cb52dad87b39fb8851d7a3011196f2d1957490e0bd16f0be8",
            ),
        )
    }

    @Test
    fun readsThePairingLink() {
        val fp = "ab".repeat(32)
        val link = PairLink.parse("editr://pair?v=1&n=Studio%20Mac&h=studio.local,192.168.1.20&p=47820&fp=$fp&c=12345678")!!
        assertEquals("Studio Mac", link.name)
        assertEquals(listOf("studio.local", "192.168.1.20"), link.hosts)
        assertEquals(47820, link.port)
        assertEquals(fp, link.fingerprint)
        assertEquals("12345678", link.code)
        // Without the Mac's key or a full code, a link can't pin anything.
        assertNull(PairLink.parse("editr://pair?n=Mac&c=12345678"))
        assertNull(PairLink.parse("editr://pair?fp=$fp&c=123"))
        assertNull(PairLink.parse("https://example.com/?fp=$fp&c=12345678"))
    }

    @Test
    fun knowsWhichAddressesWorkAwayFromHome() {
        val anywhere = listOf("100.101.1.2", "studio.tail1234.ts.net")
        anywhere.forEach { assertEquals(true, com.editr.android.ui.addressKind(it).contains("anywhere")) }
        val home = listOf("192.168.1.20", "studio.local", "100.200.1.1")
        home.forEach { assertEquals(false, com.editr.android.ui.addressKind(it).contains("anywhere")) }
    }

    @Test
    fun summariesReadAsPlainWords() {
        assertEquals(
            "Mara is a surgeon at Harbour Hospital.",
            com.editr.android.data.NoteRow.readable("- Mara is a surgeon at Harbour Hospital. _(chatgpt · learned 2025-12)_"),
        )
    }

    @Test
    fun parsesStatementsAndTheirSources() {
        val blocks = parseNote(
            "---\ntitle: Sourdough\n---\n# Sourdough\n\n## Overview\n\n- Feeds the starter on Sundays. _(chatgpt · learned 2026-03)_\n- Uses rye flour.\n",
        )
        assertEquals(Block.Heading(1, "Sourdough"), blocks[0])
        assertEquals(Block.Heading(2, "Overview"), blocks[1])
        assertEquals(Block.Statement("Feeds the starter on Sundays.", "chatgpt · learned 2026-03", 0), blocks[2])
        assertEquals(Block.Statement("Uses rye flour.", null, 0), blocks[3])
        assertEquals("you · happened 2026-06", describeTag("user · effective 2026-06"))
    }

    @Test
    fun theComputerIsCalledWhatItIs() {
        val fp = "a".repeat(64)
        // QR codes from Macs before PCs could pair have no os, and came from Macs.
        assertEquals("mac", PairLink.parse("editr://pair?n=Studio&fp=$fp&c=12345678")!!.platform)
        assertEquals("windows", PairLink.parse("editr://pair?n=Desk&fp=$fp&c=12345678&os=windows")!!.platform)
        Computer.set("mac")
        assertEquals("Mac", Computer.word)
        Computer.set("windows")
        assertEquals("PC", Computer.word)
        assertEquals("PC", Computer.title)
        Computer.set("")
        assertEquals("computer", Computer.word)
        assertEquals("Computer", Computer.title)
    }

    @Test
    fun liveRepliesAreShortenedForListening() {
        assertEquals("Done. See the docs and: (code in the chat) a link", PhoneLive.forSpeech("**Done.** See [the docs](https://x.y) and:\n```kotlin\nval a = 1\n```\nhttps://example.com"))
        assertTrue(PhoneLive.forSpeech("This is a sentence. ".repeat(60)).endsWith("The rest is in the chat."))
    }

    @Test
    fun computerUseIsOffUntilTheMacAllowsIt() {
        assertFalse(DeviceSettings().canWatchComputer)
        assertFalse(DeviceSettings(computer = "watch").canControlComputer)
        assertTrue(DeviceSettings(computer = "control").canControlComputer)
        assertFalse(DeviceSettings(chat = "read", computer = "control").canControlComputer)
    }
}
