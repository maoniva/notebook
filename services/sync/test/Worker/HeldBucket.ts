import { hold } from "./Hooks.ts";

type R2Value = ReadableStream | ArrayBuffer | ArrayBufferView | string | null | Blob;

export class HeldBucket implements R2Bucket {
  readonly #bucket: R2Bucket;

  constructor(bucket: R2Bucket) {
    this.#bucket = bucket;
  }

  head(key: string): Promise<R2Object | null> {
    return this.#bucket.head(key);
  }

  get(key: string, options: R2GetOptions & { onlyIf: R2Conditional | Headers }): Promise<R2ObjectBody | R2Object | null>;

  get(key: string, options?: R2GetOptions): Promise<R2ObjectBody | null>;

  async get(key: string, options?: R2GetOptions): Promise<R2ObjectBody | R2Object | null> {
    const object = await this.#bucket.get(key, options);

    await hold(`blob-${key.split("/")[2] ?? ""}`);

    return object;
  }

  put(key: string, value: R2Value, options?: R2PutOptions & { onlyIf: R2Conditional | Headers }): Promise<R2Object | null>;

  put(key: string, value: R2Value, options?: R2PutOptions): Promise<R2Object>;

  put(key: string, value: R2Value, options?: R2PutOptions): Promise<R2Object | null> {
    return this.#bucket.put(key, value, options);
  }

  createMultipartUpload(key: string, options?: R2MultipartOptions): Promise<R2MultipartUpload> {
    return this.#bucket.createMultipartUpload(key, options);
  }

  resumeMultipartUpload(key: string, uploadId: string): R2MultipartUpload {
    return this.#bucket.resumeMultipartUpload(key, uploadId);
  }

  delete(keys: string | string[]): Promise<void> {
    return this.#bucket.delete(keys);
  }

  list(options?: R2ListOptions): Promise<R2Objects> {
    return this.#bucket.list(options);
  }
}
