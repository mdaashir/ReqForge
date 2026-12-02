import type { Collection, CollectionItem, Request } from '../types'

function updateRequestItems(
  items: CollectionItem[],
  requestId: string,
  request: Request
): CollectionItem[] | null {
  for (let index = 0; index < items.length; index += 1) {
    const item = items[index]
    if (!item) continue

    if (item.type === 'request' && item.id === requestId) {
      const updatedItems = [...items]
      const { type: _type, request: nestedRequest, ...flattenedRequest } = item
      const updatedRequest: Request = {
        ...flattenedRequest,
        ...nestedRequest,
        ...request,
        id: nestedRequest?.id ?? item.id,
        name: nestedRequest?.name ?? item.name,
      }

      // Rust collections flatten Request fields into CollectionItem; preserve nested demo items too.
      updatedItems[index] = nestedRequest
        ? { ...item, request: updatedRequest }
        : { ...updatedRequest, id: item.id, name: item.name, type: 'request' }
      return updatedItems
    }

    if (item.type === 'folder') {
      const children = updateRequestItems(item.children ?? [], requestId, request)
      if (children) {
        const updatedItems = [...items]
        updatedItems[index] = { ...item, children }
        return updatedItems
      }
    }
  }

  return null
}

export function updateCollectionRequest(
  collection: Collection,
  requestId: string,
  request: Request
): Collection | null {
  const items = updateRequestItems(collection.items, requestId, request)
  return items ? { ...collection, items, updatedAt: Date.now() } : null
}

export function saveRequestToCollection(
  collections: Collection[],
  collectionId: string,
  requestId: string,
  request: Request
): { collections: Collection[]; collection: Collection } | null {
  let updatedCollection: Collection | undefined
  const updatedCollections = collections.map(collection => {
    if (collection.id !== collectionId) return collection
    const updated = updateCollectionRequest(collection, requestId, request)
    if (!updated) return collection

    updatedCollection = updated
    return updated
  })

  return updatedCollection
    ? { collections: updatedCollections, collection: updatedCollection }
    : null
}
