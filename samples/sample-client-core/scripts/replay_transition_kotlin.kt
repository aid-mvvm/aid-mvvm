import uniffi.aid_mvvm_router.replayTransitionConformanceJson
import java.io.File
import kotlin.system.exitProcess

fun main(args: Array<String>) {
    if (args.isEmpty()) {
        System.err.println("error: usage: replay_transition_kotlin <fixture-path>")
        exitProcess(2)
    }
    try {
        val fixtureJson = File(args[0]).readText()
        val result = replayTransitionConformanceJson(fixtureJson)
        println(result)
    } catch (error: Exception) {
        System.err.println("error: transition replay failed: ${error.message}")
        exitProcess(1)
    }
}
