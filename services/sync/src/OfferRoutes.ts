import {
  approveRequest,
  linkClaimRequest,
  linkResultReply,
  linkResultRequest,
  type OfferID,
  offerReply,
  offerRequest,
  offerStatusReply,
  okReply,
} from "./Protocol/index.ts";

import { type ClaimRoute, commit, type LibraryContext, type OfferRoute, requestBody, type Signed } from "./Context.ts";
import { checkRegistration } from "./Devices.ts";
import { directoryShard } from "./Env.ts";
import { badRequest, jsonReply, notFound, Refusal, refusalReply, reply } from "./Http.ts";
import { broadcast } from "./Sockets.ts";
import { approveOffer, cancelOffer, claimOffer, createOffer, deleteOffer, expireOffers, offerStatus, takeResult } from "./Linking.ts";

async function unlist(context: LibraryContext, offer: OfferID): Promise<void> {
  await context.env.DIRECTORY.getByName(directoryShard(offer)).remove(offer);
}

async function openOffer(context: LibraryContext, signed: Signed, request: Request): Promise<Response> {
  const offer = await requestBody(request, offerRequest);

  await Promise.all(commit(context, signed.credential, (_meta, now) => expireOffers(context.sql, now)).map((stale) => unlist(context, stale)));

  const created = commit(context, signed.credential, (_meta, now) => createOffer(context.sql, signed.device, offer, now));

  if (created instanceof Refusal) {
    return refusalReply(created);
  }

  if (!(await context.env.DIRECTORY.getByName(directoryShard(offer.offerID)).register(offer.offerID, context.library, created.expiresAt))) {
    deleteOffer(context.sql, offer.offerID);

    return refusalReply(badRequest("offerID is already in use"));
  }

  return jsonReply(offerReply, created);
}

export async function offerRoute(context: LibraryContext, route: OfferRoute, signed: Signed, request: Request): Promise<Response> {
  switch (route.kind) {
    case "createOffer": {
      return openOffer(context, signed, request);
    }

    case "offerStatus": {
      return reply(offerStatusReply, offerStatus(context.sql, signed.device, route.offerID, context.settings.now()));
    }

    case "cancelOffer": {
      if (!commit(context, signed.credential, (_meta, now) => cancelOffer(context.sql, signed.device, route.offerID, now))) {
        return refusalReply(notFound);
      }

      await unlist(context, route.offerID);

      return jsonReply(okReply, { ok: true });
    }

    case "approveLink": {
      const approval = await requestBody(request, approveRequest);
      const outcome = commit(context, signed.credential, (_meta, now) => approveOffer(context.sql, signed.device, approval, now));

      return outcome instanceof Refusal ? refusalReply(outcome) : jsonReply(okReply, { ok: true });
    }

    default: {
      return refusalReply(notFound);
    }
  }
}

async function claimLink(context: LibraryContext, request: Request): Promise<Response> {
  const claim = await requestBody(request, linkClaimRequest);

  await checkRegistration(claim.device);

  const now = context.settings.now();
  const outcome = commit(context, null, () => claimOffer(context.sql, claim, now));

  if (outcome.kind === "gone") {
    await unlist(context, claim.offerID);

    return refusalReply(notFound);
  }

  broadcast(context.sockets(), { type: "linkClaimed", offerID: claim.offerID }, now, (device) => device === outcome.creator);

  return jsonReply(okReply, { ok: true });
}

async function linkResult(context: LibraryContext, request: Request): Promise<Response> {
  const query = await requestBody(request, linkResultRequest);
  const outcome = commit(context, null, (_meta, now) => takeResult(context.sql, query, now));

  if (!(outcome instanceof Refusal) && outcome.state === "approved") {
    await unlist(context, query.offerID);
  }

  return reply(linkResultReply, outcome);
}

export function claimRoute(context: LibraryContext, route: ClaimRoute, request: Request): Promise<Response> {
  return route.kind === "claimLink" ? claimLink(context, request) : linkResult(context, request);
}
