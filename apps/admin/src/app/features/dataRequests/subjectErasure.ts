import 'server-only';

import { prisma } from '@superadmin/database';

import { ERASED_SUBJECT, isErasedSubjectKey } from '@/app/constants';
import {
  subjectConsentUpdate,
  subjectErasureCounts,
  subjectErasureQueries,
  subjectErasureReport,
  subjectEventUpdate,
} from '@/app/lib/native';

import { normalizeSubjectEmail } from './subjectData';

/**
 * What an erasure removed, and what it deliberately kept.
 *
 * The retained counts are not padding: an operator has to tell the data subject
 * what still exists and why, and a number they can quote beats an assertion
 * they cannot check. The reasons themselves are prose and live with the view
 * that renders them, not in this payload.
 */
export interface SubjectErasureReport {
  erasedAt: string;
  subjectEmail: string;
  deleted: {
    contactLeads: number;
    contactRequests: number;
  };
  /** Rows kept as proof, counted after their subject-identifying fields were removed. */
  retained: {
    consentSubjects: number;
    consentEvents: number;
    dataRequests: number;
  };
}

/**
 * Carries out a GDPR erasure across the email-keyed side of the register.
 *
 * The mirror of `collectSubjectData`, and deliberately unlike it in one way:
 * that export degrades per section, because a partial answer inside the
 * statutory month beats no answer at all. An erasure must not. A half-applied
 * erasure leaves the panel holding data it has told someone it deleted, so
 * every read and write here runs in one transaction and either all of it lands
 * or none of it does.
 *
 * What it does, and the reason each table gets the treatment it gets:
 *
 * - `ContactLead` is deleted, and `ContactRequest` goes with it through the
 *   schema's `onDelete: Cascade`. This is the marketing record; an erasure
 *   request removes the basis for holding it.
 * - `ConsentSubject` keeps its row and loses every identifier on it. Art. 7(1)
 *   requires the controller to be able to demonstrate that consent was
 *   obtained, and `ConsentEvent` — which the schema documents as append-only
 *   precisely so the history stays provable — hangs off `subjectId`, not off
 *   any identifier. What Art. 7(1) needs is the category, the grant or
 *   withdrawal, the source, the policy version and the time. It does not need
 *   `email`, `userId`, the device key in `consentId`, or the `userAgent` on
 *   each event, so all four go and the proof is untouched.
 * - `DataRequest` keeps its row and loses its subject-identifying fields.
 *   Art. 17(3)(e) covers what is necessary for legal claims, and Art. 5(1)(c)
 *   and (e) still require minimisation and storage limitation — so the type,
 *   the status and the dates stay as the proof that a request of that kind was
 *   answered inside its month, while `subjectEmail` and the controller's
 *   free-text `notes` about the person do not.
 *
 * The cost of that last one is real and worth stating: after an erasure the
 * panel can no longer show WHOSE request a given row was. That is the trade
 * Art. 5(1)(c) asks for — the row proves a request was handled in time, and it
 * stops being a durable record of the person who made it.
 *
 * `AuditEvent` is not addressed here at all: since #275 it is append-only by
 * database trigger, so there is nothing to decide.
 */
export async function eraseSubjectData(rawEmail: string): Promise<SubjectErasureReport> {
  const subjectEmail = normalizeSubjectEmail(rawEmail);

  const queries = subjectErasureQueries(
    subjectEmail,
    isErasedSubjectKey(subjectEmail),
    ERASED_SUBJECT
  );
  if (!queries) {
    const at = new Date().toISOString();
    const { deleted, retained } = subjectErasureCounts();
    return subjectErasureReport(at, subjectEmail, deleted, retained);
  }

  const { deleted, retained } = await prisma.$transaction(async (tx) => {
    const [contactRequests, consentSubjects, consentEvents, dataRequests] = await Promise.all([
      tx.contactRequest.count(queries.contacts),
      tx.consentSubject.findMany(queries.subjects),
      tx.consentEvent.count(queries.events),
      tx.dataRequest.count(queries.requests),
    ]);
    const ids = consentSubjects.map((s) => s.id);

    const lead = await tx.contactLead.deleteMany(queries.leads);
    await tx.consentEvent.updateMany(subjectEventUpdate(ids));
    await Promise.all(
      ids.map((id) => tx.consentSubject.update(subjectConsentUpdate(id, `${ERASED_SUBJECT}:${id}`)))
    );
    await tx.dataRequest.updateMany(queries.redact);

    return subjectErasureCounts(
      lead.count,
      contactRequests,
      ids.length,
      consentEvents,
      dataRequests
    );
  });

  return subjectErasureReport(new Date().toISOString(), subjectEmail, deleted, retained);
}
