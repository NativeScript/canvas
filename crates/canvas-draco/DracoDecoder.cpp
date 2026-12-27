#include "DracoGlue.h"

#include "draco/attributes/attribute_octahedron_transform.h"
#include "draco/attributes/attribute_quantization_transform.h"
#include "draco/javascript/emscripten/decoder_webidl_wrapper.h"

// The JS array can be collected while the buffer still points into it.
class CanvasDecoderBuffer : public draco::DecoderBuffer {
public:
    void Init(const char *data, size_t size) {
        copy_.assign(data, data + size);
        draco::DecoderBuffer::Init(copy_.data(), size);
    }

private:
    std::vector<char> copy_;
};

// The wrapper's version overflows with more than four components.
static bool cd_attribute_float(const draco::PointAttribute &attribute, uint32_t index, DracoFloat32Array *out) {
    std::vector<float> values(attribute.num_components(), -2.f);
    if (!attribute.ConvertValue<float>(draco::AttributeValueIndex(index), values.data())) {
        return false;
    }
    out->MoveData(std::move(values));
    return true;
}

#include "DracoDecoderBindings.inc"
