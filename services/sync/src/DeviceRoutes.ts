import {
  authMessage,
  challengeReply,
  challengeRequest,
  claimLibraryRequest,
  deletedCloseCode,
  devicesReply,
  libraryReply,
  okReply,
  recoverRequest,
  recoveryCounterReply,
  sessionReply,
  sessionRequest,
} from "./Protocol/index.ts";

import { type AccessRoute, commit, type DeviceRoute, type LibraryContext, requestBody, type Signed } from "./Context.ts";
import { sha256, verifySignature } from "./Crypto.ts";
import { admitDevice, checkRegistration, isFounder, issueChallenge, listDevices, newSession, openSession, revokeDevice, takeChallenge } from "./Devices.ts";
import { directoryShard } from "./Env.ts";
import { jsonReply, notFound, Refusal, refusalReply, reply, unauthorized } from "./Http.ts";
import { allOffers } from "./Linking.ts";
import { installRecovery, recover, recoveryCounter } from "./Recovery.ts";
import { createLibrary, eraseLibrary, libraryState } from "./Schema.ts";
import { closeDevice, refuse } from "./Sockets.ts";

export async function claimLibrary(context: LibraryContext, request: Request): Promise<Response> {
  const claim = await requestBody(request, claimLibraryRequest);

  await checkRegistration(claim.device);

  const state = libraryState(context.sql);

  if (state.state === "deleted") {
    return refusalReply(notFound);
  }

  if (state.state === "active") {
    return isFounder(context.sql, claim.device)
      ? jsonReply(libraryReply, { libraryID: state.meta.libraryID, generation: state.meta.generation })
      : refusalReply(new Refusal({ error: "libraryExists" }));
  }

  const now = context.settings.now();

  context.storage.transactionSync(() => {
    createLibrary(context.sql, context.library, now);
    admitDevice(context.sql, claim.device, null, now);
    installRecovery(context.sql, claim.verifier);
  });

  return jsonReply(libraryReply, { libraryID: context.library, generation: 1 });
}

async function deleteLibrary(context: LibraryContext, signed: Signed): Promise<Response> {
  const offers = commit(context, signed.credential, (_meta, now) => {
    const listed = allOffers(context.sql);

    eraseLibrary(context.sql, now);

    return listed;
  });

  await context.storage.setAlarm(Date.now());

  for (const socket of context.sockets()) {
    refuse(socket, { type: "libraryDeleted" }, deletedCloseCode);
  }

  await Promise.all(offers.map((offer) => context.env.DIRECTORY.getByName(directoryShard(offer)).remove(offer)));

  return jsonReply(okReply, { ok: true });
}

export function deviceRoute(context: LibraryContext, route: DeviceRoute, signed: Signed): Response | Promise<Response> {
  switch (route.kind) {
    case "devices": {
      return jsonReply(devicesReply, { devices: listDevices(context.sql) });
    }

    case "revokeDevice": {
      if (!commit(context, signed.credential, (_meta, now) => revokeDevice(context.sql, route.deviceID, now))) {
        return refusalReply(notFound);
      }

      closeDevice(context.sockets(), route.deviceID);

      return jsonReply(okReply, { ok: true });
    }

    case "deleteLibrary": {
      return deleteLibrary(context, signed);
    }

    default: {
      return refusalReply(notFound);
    }
  }
}

async function startSession(context: LibraryContext, request: Request): Promise<Response> {
  const attempt = await requestBody(request, sessionRequest);
  const signPub = commit(context, null, (_meta, now) => takeChallenge(context.sql, attempt, now));

  if (signPub instanceof Refusal) {
    return refusalReply(signPub);
  }

  if (!(await verifySignature(signPub, attempt.signature, authMessage(context.library, attempt.nonce)))) {
    return refusalReply(unauthorized);
  }

  const session = await newSession();

  return reply(
    sessionReply,
    commit(context, null, (_meta, now) => openSession(context.sql, attempt.deviceID, session, now)),
  );
}

async function recoverDevice(context: LibraryContext, request: Request): Promise<Response> {
  const recovery = await requestBody(request, recoverRequest);

  await checkRegistration(recovery.device);

  const proofHash = await sha256(recovery.proof);

  return reply(
    recoveryCounterReply,
    commit(context, null, (_meta, now) => recover(context.sql, recovery, proofHash, now)),
  );
}

export async function accessRoute(context: LibraryContext, route: AccessRoute, request: Request): Promise<Response> {
  switch (route.kind) {
    case "challenge": {
      const asked = await requestBody(request, challengeRequest);

      return jsonReply(
        challengeReply,
        commit(context, null, (_meta, now) => issueChallenge(context.sql, asked, now)),
      );
    }

    case "session": {
      return startSession(context, request);
    }

    case "recoveryCounter": {
      return jsonReply(recoveryCounterReply, recoveryCounter(context.sql));
    }

    case "recover": {
      return recoverDevice(context, request);
    }

    default: {
      return refusalReply(notFound);
    }
  }
}
