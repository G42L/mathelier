package io.github.g42l.mathelier.core

import org.json.JSONObject

enum class Purpose(val key: String) { Loan("loan"), Savings("savings") }

/** The one number that is calculated from the others. */
enum class Unknown(val key: String, private val loan: String, private val savings: String) {
    Amount("amount", word("Loan"), word("At the start")),
    Rate("rate", word("Interest % per year"), word("Interest % per year")),
    Count("count", word("Number of payments"), word("Number of deposits")),
    Payment("payment", word("Payment"), word("Deposit")),
    End("end", word("Left to pay at the end"), word("At the end"));

    fun label(purpose: Purpose) = tr(if (purpose == Purpose.Loan) loan else savings)
}

/** A loan or savings, as typed. */
data class Plan(
    val purpose: Purpose,
    val unknown: Unknown,
    val values: Map<Unknown, String>,
    /** Payments per year. */
    val perYear: Int = 12,
    /** How often a year interest is added; 0 for with every payment. */
    val compounds: Int = 0,
    /** Payments at the start of each period. */
    val early: Boolean = false,
) {
    fun json(): JSONObject {
        val o = JSONObject()
        for (u in Unknown.entries) o.put(u.key, values[u].orEmpty())
        return o.put("purpose", purpose.key).put("unknown", unknown.key)
            .put("per_year", perYear).put("compounds", compounds).put("early", early)
    }

    companion object {
        val Loan = Plan(
            Purpose.Loan, Unknown.Payment,
            mapOf(Unknown.Amount to "200000", Unknown.Rate to "3.5", Unknown.Count to "240", Unknown.End to "0"),
        )
        val Savings = Plan(
            Purpose.Savings, Unknown.End,
            mapOf(Unknown.Amount to "1000", Unknown.Rate to "2", Unknown.Count to "120", Unknown.Payment to "100"),
        )
    }
}

/** A result with facts about it, ready to show. */
data class Money(
    val result: String,
    val lines: List<Pair<String, String>>,
    val note: String?,
    /** Years and balances, for a picture. */
    val points: List<Pair<Double, Double>>,
)

/** One payment, or a year of them, as text. */
data class PaymentLine(val number: Int, val payment: String, val interest: String, val balance: String)
