package com.local.vaultkey

import android.app.PendingIntent
import android.app.assist.AssistStructure
import android.content.Intent
import android.os.CancellationSignal
import android.service.autofill.AutofillService
import android.service.autofill.Dataset
import android.service.autofill.FillCallback
import android.service.autofill.FillRequest
import android.service.autofill.FillResponse
import android.service.autofill.SaveCallback
import android.service.autofill.SaveRequest
import android.view.autofill.AutofillId
import android.widget.RemoteViews

/**
 * Native Android AutofillService integration for VaultKey.
 *
 * When enabled under Android Settings -> Passwords & accounts -> Autofill service -> VaultKey,
 * Android invokes this service whenever a login or password field is focused.
 * This initial version surfaces a clean "Open VaultKey" prompt chip above the keyboard
 * that launches the encrypted vault without exposing plaintext credentials in memory.
 */
class VaultKeyAutofillService : AutofillService() {

    override fun onFillRequest(
        request: FillRequest,
        cancellationSignal: CancellationSignal,
        callback: FillCallback
    ) {
        val contexts = request.fillContexts
        if (contexts.isEmpty()) {
            callback.onSuccess(null)
            return
        }

        val structure = contexts.last().structure
        val fields = findCredentialFields(structure)
        if (fields.isEmpty()) {
            callback.onSuccess(null)
            return
        }

        val authIntent = Intent(this, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            putExtra("vaultkey_action", "search")
            structure.activityComponent?.packageName?.let { pkg ->
                putExtra("vaultkey_autofill_package", pkg)
            }
        }

        val pendingIntent = PendingIntent.getActivity(
            this,
            2001,
            authIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val presentation = RemoteViews(packageName, android.R.layout.simple_list_item_1).apply {
            setTextViewText(android.R.id.text1, getString(R.string.vaultkey_autofill_prompt))
        }

        val datasetBuilder = Dataset.Builder(presentation)
        fields.forEach { fieldId ->
            datasetBuilder.setValue(fieldId, null)
        }
        datasetBuilder.setAuthentication(pendingIntent.intentSender)

        val response = FillResponse.Builder()
            .addDataset(datasetBuilder.build())
            .build()

        callback.onSuccess(response)
    }

    override fun onSaveRequest(request: SaveRequest, callback: SaveCallback) {
        // Automatic save is intentionally deferred until native vault unlock/biometric bridge is added.
        callback.onSuccess()
    }

    private fun findCredentialFields(structure: AssistStructure): List<AutofillId> {
        val ids = mutableListOf<AutofillId>()
        for (i in 0 until structure.windowNodeCount) {
            val rootNode = structure.getWindowNodeAt(i).rootViewNode
            collectFields(rootNode, ids)
        }
        return ids
    }

    private fun collectFields(node: AssistStructure.ViewNode?, out: MutableList<AutofillId>) {
        if (node == null) return
        val hints = node.autofillHints
        val isCredentialHint = hints != null && hints.any { hint ->
            hint.equals("password", ignoreCase = true) ||
                hint.equals("username", ignoreCase = true) ||
                hint.equals("emailAddress", ignoreCase = true) ||
                hint.equals("newPassword", ignoreCase = true)
        }
        val inputType = node.inputType
        val isPasswordInput = (inputType and android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD) != 0 ||
            (inputType and android.text.InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD) != 0 ||
            (inputType and android.text.InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD) != 0

        val id = node.autofillId
        if (id != null && (isCredentialHint || isPasswordInput)) {
            out.add(id)
        }

        for (i in 0 until node.childCount) {
            collectFields(node.getChildAt(i), out)
        }
    }
}
