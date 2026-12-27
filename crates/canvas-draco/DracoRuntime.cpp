#include <cstdlib>
#include <mutex>
#include <new>

#include "DracoGlue.h"

// A corrupt file can claim billions of points.
void *operator new(size_t size) {
    constexpr size_t kLimit = size_t(512) << 20;
    void *p = size > kLimit ? nullptr : std::malloc(size == 0 ? 1 : size);
    if (p == nullptr) {
        throw std::bad_alloc();
    }
    return p;
}

extern "C" CD_EXPORT std::atomic<int> canvas_draco_pending{0};

namespace {

// 10 bits of generation, 20 of index: a V8 small integer.
constexpr uint32_t kIndexBits = 20;
constexpr uint32_t kIndexMask = (1u << kIndexBits) - 1;
constexpr uint32_t kGenerations = 1u << 10;
constexpr uint32_t kChunk = 1024;

struct Slot {
    std::atomic<uint32_t> handle{0};
    uint32_t generation = 0;
    CDType type{};
    void *object = nullptr;
    CDDelete destroy = nullptr;
    std::vector<uint32_t> borrowed;
};

std::atomic<Slot *> gChunks[(kIndexMask + 1) / kChunk];
// Lookups take no lock.
std::mutex gLock;
uint32_t gSlots = 0;
auto &gFree = *new std::vector<uint32_t>();

thread_local bool tHasError = false;
thread_local char tError[256];

Slot *Find(uint32_t handle) {
    const uint32_t index = handle & kIndexMask;
    Slot *chunk = gChunks[index / kChunk].load(std::memory_order_acquire);
    if (handle == 0 || chunk == nullptr) {
        return nullptr;
    }
    Slot *slot = &chunk[index % kChunk];
    return slot->handle.load(std::memory_order_acquire) == handle ? slot : nullptr;
}

uint32_t Add(CDType type, void *object, CDDelete destroy) {
    uint32_t index;
    if (gFree.empty()) {
        if (gSlots > kIndexMask) {
            throw std::runtime_error("Too many live Draco objects: destroy() the ones you are done with");
        }
        index = gSlots;
        if (index % kChunk == 0) {
            gChunks[index / kChunk].store(new Slot[kChunk], std::memory_order_release);
        }
        gSlots++;
    } else {
        index = gFree.back();
        gFree.pop_back();
    }
    Slot &slot = gChunks[index / kChunk].load(std::memory_order_relaxed)[index % kChunk];
    slot.generation = slot.generation + 1 == kGenerations ? 1 : slot.generation + 1;
    slot.type = type;
    slot.object = object;
    slot.destroy = destroy;
    const uint32_t handle = (slot.generation << kIndexBits) | index;
    slot.handle.store(handle, std::memory_order_release);
    return handle;
}

void Remove(uint32_t handle) {
    Slot *slot = Find(handle);
    if (slot == nullptr) {
        return;
    }
    auto borrowed = std::move(slot->borrowed);
    slot->borrowed.clear();
    for (uint32_t child : borrowed) {
        Remove(child);
    }
    slot->handle.store(0, std::memory_order_release);
    gFree.push_back(handle & kIndexMask);
}

}  // namespace

uint32_t cd_add(CDType type, void *object, CDDelete destroy) {
    std::lock_guard<std::mutex> lock(gLock);
    return Add(type, object, destroy);
}

uint32_t cd_borrow(CDType type, const void *object, uint32_t owner) {
    if (object == nullptr) {
        return 0;
    }
    std::lock_guard<std::mutex> lock(gLock);
    Slot *slot = Find(owner);
    if (slot == nullptr) {
        return 0;
    }
    for (uint32_t child : slot->borrowed) {
        Slot *s = Find(child);
        if (s != nullptr && s->object == object && s->type == type) {
            return child;
        }
    }
    const uint32_t handle = Add(type, const_cast<void *>(object), nullptr);
    slot->borrowed.push_back(handle);
    return handle;
}

void *cd_find(uint32_t handle, CDType type) {
    Slot *slot = Find(handle);
    return slot != nullptr && cd_is(slot->type, type) ? slot->object : nullptr;
}

void cd_release_borrowed(uint32_t handle) {
    std::lock_guard<std::mutex> lock(gLock);
    if (Slot *slot = Find(handle)) {
        auto borrowed = std::move(slot->borrowed);
        slot->borrowed.clear();
        for (uint32_t child : borrowed) {
            Remove(child);
        }
    }
}

void cd_destroy(uint32_t handle) {
    void *object = nullptr;
    CDDelete destroy = nullptr;
    {
        std::lock_guard<std::mutex> lock(gLock);
        Slot *slot = Find(handle);
        if (slot == nullptr || slot->destroy == nullptr) {
            return;
        }
        object = slot->object;
        destroy = slot->destroy;
        Remove(handle);
    }
    destroy(object);
}

double cd_fail(const char *message) {
    if (!tHasError) {
        tHasError = true;
        std::strncpy(tError, message, sizeof(tError) - 1);
        canvas_draco_pending.fetch_add(1, std::memory_order_relaxed);
    }
    return 0;
}

extern "C" CD_EXPORT const char *canvas_draco_take_error(void) {
    if (!tHasError) {
        return nullptr;
    }
    tHasError = false;
    canvas_draco_pending.fetch_sub(1, std::memory_order_relaxed);
    return tError;
}
