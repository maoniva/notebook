import {
  type BlobKey,
  blobReference,
  fetchReply,
  fetchRequest,
  libraryReply,
  limits,
  prepareReply,
  pullReply,
  pullRequest,
  pushReply,
  pushRequest,
} from "./Protocol/index.ts";

import { abandonBlobs, blobObjectKey, forgetUpload, reserveBlob, storeBlob, storedUpload, type Upload } from "./Blobs.ts";
import { commit, type LibraryContext, type RecordRoute, requestBody, type Signed } from "./Context.ts";
import { touchDevice } from "./Devices.ts";
import { jsonReply, notFound, readBody, readJson, Refusal, refusalReply, reply } from "./Http.ts";
import { fetchRecords, pull, push, resetRecords } from "./Records.ts";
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

  if (outcome.released) {
    await context.wake();
  }

  return jsonReply(pushReply, outcome.reply);
}

async function resetLibrary(context: LibraryContext, signed: Signed): Promise<Response> {
  const next = commit(context, signed.credential, (meta) => {
    resetRecords(context.sql);
    abandonBlobs(context.sql);

    return { libraryID: meta.libraryID, generation: meta.generation + 1 };
  });

  await context.storage.setAlarm(Date.now());
  broadcast(context.sockets(), { type: "changesAvailable", cursor: { generation: next.generation, seq: 0, floor: 0 } }, context.settings.now(), (other) => other !== signed.device);

  return jsonReply(libraryReply, next);
}

async function putBlob(context: LibraryContext, signed: Signed, key: BlobKey, request: Request): Promise<Response> {
  const upload = commit(context, signed.credential, (meta, now) => reserveBlob(context.sql, meta.generation, key, now));
  const objectKey = blobObjectKey(context.library, upload);

  await context.wake();

  try {
    const body = await readBody(request, limits.blobBytes);

    await context.env.BLOBS.put(objectKey, body);

    const stored = commit(context, signed.credential, (meta, now) => storeBlob(context.sql, meta, upload, body.byteLength, now, context.settings.quotaBytes));

    return jsonReply(blobReference, stored);
  } catch (error) {
    await context.env.BLOBS.delete(objectKey);
    forgetUpload(context.sql, upload);

    throw error;
  }
}

function servedUpload(context: LibraryContext, signed: Signed, key: BlobKey): Upload {
  return commit(context, signed.credential, (meta) => {
    const upload = storedUpload(context.sql, meta.generation, key);

    if (upload === null) {
      throw notFound;
    }

    return upload;
  });
}

async function getBlob(context: LibraryContext, signed: Signed, key: BlobKey): Promise<Response> {
  const upload = servedUpload(context, signed, key);
  const object = await context.env.BLOBS.get(blobObjectKey(context.library, upload));

  try {
    if (object === null || servedUpload(context, signed, key).attempt !== upload.attempt) {
      throw notFound;
    }
  } catch (error) {
    await object?.body.cancel();

    throw error;
  }

  return new Response(object.body, { headers: { "content-length": String(object.size) } });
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

    case "reset": {
      return resetLibrary(context, signed);
    }

    case "putBlob": {
      return putBlob(context, signed, route.key, request);
    }

    case "getBlob": {
      return getBlob(context, signed, route.key);
    }

    default: {
      return refusalReply(notFound);
    }
  }
}
