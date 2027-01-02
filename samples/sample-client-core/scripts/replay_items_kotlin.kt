import uniffi.sample_client_core.ItemsApp
import uniffi.sample_client_core.ItemsEffect
import uniffi.sample_client_core.ItemsEvent
import uniffi.sample_client_core.SampleConfig
import uniffi.sample_client_core.bundledHierarchyResponse
import uniffi.sample_client_core.replayItemsFixtureJson
import java.io.File
import kotlin.system.exitProcess

fun main(args: Array<String>) {
    if (args.isEmpty()) {
        System.err.println("error: usage: replay_items_kotlin <fixture-path>")
        exitProcess(2)
    }
    try {
        val fixturePath = File(args[0])
        val fixtureFiles: List<File> = if (fixturePath.isDirectory) {
            fixturePath.listFiles { file -> file.isFile && file.name.endsWith(".json") }
                ?.sortedBy { it.name }
                ?: emptyList()
        } else {
            listOf(fixturePath)
        }

        for (fixtureFile in fixtureFiles) {
            replayItemsFixtureJson(fixtureFile.readText())
        }

        // Direct UniFFI check: deep-link into a nested hierarchy, verify the
        // scheduled effects, answer the first load, and close the app.
        val app = ItemsApp(SampleConfig(apiBaseUrl = "https://example.invalid", environment = "test", maxItems = 20u))
        val outcome = app.dispatch(ItemsEvent.OpenDeepLink(url = "aid-sample://collections/col-1/items/item-1/details/det-1"))
        check(outcome.effectSchedules.size == 4) {
            "expected 4 effect schedules, got ${outcome.effectSchedules.size}"
        }
        val firstLoad = outcome.effects.filterIsInstance<ItemsEffect.LoadScreen>().firstOrNull()
            ?: error("no ItemsEffect.LoadScreen found in dispatch outcome")
        val response = bundledHierarchyResponse(firstLoad.request)
        app.submitApiResponse(firstLoad.effectId, response)
        app.closeScreen()

        println("ok: replayed ${fixtureFiles.size} items fixture(s) via Kotlin UniFFI")
    } catch (error: Exception) {
        System.err.println("error: items replay failed: ${error.message}")
        exitProcess(1)
    }
}
