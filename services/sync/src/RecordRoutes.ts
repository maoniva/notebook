import {
  fetchReply,
  fetchRequest,
  limits,
  prepareReply,
  pullReply,
  pullRequest,
  pushReply,
  pushRequest,
} from "./Protocol/index.ts";

import { commit, type LibraryContext, type RecordRoute, requestBody, type Signed } from "./Context.ts";
import { touchDevice } from "./Devices.ts";
import { jsonReply, notFound, readJson, Refusal, refusalReply, reply } from "./Http.ts";
import { fetchRecords, pull, push } from "./Records.ts";
import { broadcast } from "./Sockets.ts";

async function pushRecords(context: LibraryContext, signed: Signed, request: Request): Promise<Response> {
  const batch = await readJson(request, pushRequest, limits.pushBodyBytes);
  const { retentionMs, quotaBytes } = context.settings;
  const outcome = commit(context, signed.credential, (meta, now) => push(context.sql, meta, batch, { now, retentionMs, quotaBytes }));

  if (outcome instanceof Refusal) {
    return refusalReply(outcome);
  }

  if (outcome.cursor !== null) {
    broadcast(context.sockets(), { type: "changesAvailable", cursor: outcome.cursor }, context.settings.now(), (other) => other !== signed.device);
  }

  return jsonReply(pushReply, outcome.reply);
}

export async function recordRoute(context: LibraryContext, route: RecordRoute, signed: Signed, request: Request): Promise<Response> {
  switch (route.kind) {
    case "prepare": {
      return jsonReply(
        prepareReply,
        commit(context, signed.credential, (meta, now) => {
          touchDevice(context.sql, signed.device, now);

          return { libraryID: meta.libraryID, generation: meta.generation, deviceID: signed.device };
        }),
      );
    }

    case "pull": {
      const query = await requestBody(request, pullRequest);

      return reply(pullReply, commit(context, signed.credential, (meta) => pull(context.sql, meta, query)));
    }

    case "fetchRecords": {
      const query = await requestBody(request, fetchRequest);

      return reply(fetchReply, commit(context, signed.credential, (meta) => fetchRecords(context.sql, meta, query)));
    }

    case "push": {
      return pushRecords(context, signed, request);
    }

    default: {
      return refusalReply(notFound);
    }
  }
}
