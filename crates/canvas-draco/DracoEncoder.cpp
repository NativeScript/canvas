#include "DracoGlue.h"

#include "draco/javascript/emscripten/encoder_webidl_wrapper.h"

// The encoder does not check these.
static bool cd_encodable(const draco::PointCloud *pc) {
    if (pc == nullptr) {
        return true;
    }
    const uint32_t points = pc->num_points();
    for (int i = 0; i < pc->num_attributes(); i++) {
        const draco::PointAttribute *attribute = pc->attribute(i);
        const size_t values = attribute->size();
        if (attribute->is_mapping_identity()) {
            if (values < points) {
                return false;
            }
            continue;
        }
        if (attribute->indices_map_size() < points) {
            return false;
        }
        for (draco::PointIndex p(0); p < points; ++p) {
            if (attribute->mapped_index(p).value() >= values) {
                return false;
            }
        }
    }
    if (auto *mesh = dynamic_cast<const draco::Mesh *>(pc)) {
        for (draco::FaceIndex f(0); f < mesh->num_faces(); ++f) {
            for (const draco::PointIndex p : mesh->face(f)) {
                if (p.value() >= points) {
                    return false;
                }
            }
        }
    }
    return true;
}

class CanvasExpertEncoder : public ExpertEncoder {
public:
    CanvasExpertEncoder(draco::PointCloud *pc, uint32_t handle) : ExpertEncoder(pc), handle_(handle) {}

    int EncodeToDracoBuffer(bool deduplicate, DracoInt8Array *out) {
        auto *pc = static_cast<draco::PointCloud *>(cd_find(handle_, CDType::PointCloud));
        if (pc == nullptr) {
            throw std::runtime_error("ExpertEncoder: its geometry was destroyed");
        }
        return cd_encodable(pc) ? ExpertEncoder::EncodeToDracoBuffer(deduplicate, out) : 0;
    }

private:
    uint32_t handle_;
};

#include "DracoEncoderBindings.inc"
