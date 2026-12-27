#include <algorithm>
#include <array>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <map>
#include <mutex>
#include <system_error>
#include <thread>

#include "DracoGlue.h"

#include "draco/javascript/emscripten/decoder_webidl_wrapper.h"

struct CanvasDracoGeometry {
    std::string error;
    std::vector<CanvasDracoBuffer> buffers;

    ~CanvasDracoGeometry() {
        for (auto &buffer : buffers) {
            std::free(buffer.data);
        }
    }
};

namespace {

enum class Kind { kNamed, kUniqueId, kVertices, kLayout };

struct Request {
    Kind kind;
    int32_t id;
    draco::DataType type;
};

class Pool {
public:
    static Pool &Get() {
        static auto &pool = *new Pool();
        return pool;
    }

    // Largest first.
    void Run(size_t size, std::function<void()> task) {
        std::unique_lock<std::mutex> lock(mutex_);
        tasks_.emplace(size, std::move(task));
        if (threads_ == limit_) {
            return;
        }
        threads_++;
        lock.unlock();
        try {
            std::thread([this] { Work(); }).detach();
        } catch (const std::system_error &) {
            Work();
        }
    }

private:
    void Work() {
        std::unique_lock<std::mutex> lock(mutex_);
        while (!tasks_.empty()) {
            auto task = std::move(tasks_.begin()->second);
            tasks_.erase(tasks_.begin());
            lock.unlock();
            task();
            lock.lock();
        }
        threads_--;
    }

    std::mutex mutex_;
    std::multimap<size_t, std::function<void()>, std::greater<size_t>> tasks_;
    unsigned threads_ = 0;
    const unsigned limit_ = std::min(4u, std::max(1u, std::thread::hardware_concurrency()));
};

void *Allocate(size_t size) {
    void *data = std::malloc(std::max<size_t>(size, 1));
    if (data == nullptr) {
        throw std::bad_alloc();
    }
    return data;
}

// Vertices are four-byte aligned.
void AddAttribute(const draco::PointCloud &pc, const Request &request, CanvasDracoGeometry &out) {
    out.buffers.push_back({});
    CanvasDracoBuffer &buffer = out.buffers.back();
    const draco::PointAttribute *attribute = nullptr;
    if (request.kind == Kind::kUniqueId) {
        attribute = pc.GetAttributeByUniqueId(static_cast<uint32_t>(request.id));
        if (attribute == nullptr) {
            throw std::runtime_error("No attribute with unique id " + std::to_string(request.id));
        }
    } else {
        attribute = pc.GetNamedAttribute(static_cast<draco::GeometryAttribute::Type>(request.id));
        if (attribute == nullptr) {
            return;
        }
    }
    const draco::DataType type = request.type == draco::DT_INVALID ? attribute->data_type() : request.type;
    if (draco::DataTypeLength(type) <= 0) {
        throw std::runtime_error("Unsupported attribute type");
    }
    const size_t item = draco::DataTypeLength(type);
    const size_t components = attribute->num_components();
    const size_t packed = item * components;
    const size_t stride = (packed + 3) & ~size_t(3);
    const size_t count = pc.num_points();
    if (count * packed > INT32_MAX) {
        throw std::runtime_error("The attribute is too large");
    }
    buffer.data = Allocate(count * stride);
    buffer.size = count * stride;
    buffer.count = static_cast<uint32_t>(count);
    buffer.item_size = static_cast<int32_t>(components);
    buffer.stride = static_cast<int32_t>(stride / item);
    if (!Decoder::GetAttributeDataArrayForAllPoints(pc, *attribute, type, static_cast<int>(count * packed), buffer.data)) {
        throw std::runtime_error("The attribute cannot be read as the requested type");
    }
    if (stride != packed) {
        auto *bytes = static_cast<char *>(buffer.data);
        for (size_t i = count; i-- > 0;) {
            std::memmove(bytes + i * stride, bytes + i * packed, packed);
            std::memset(bytes + i * stride + packed, 0, stride - packed);
        }
    }
}

// PlayCanvas's layout, with room for normals when the mesh has none.
struct Layout {
    struct Column {
        const draco::PointAttribute *attribute;
        size_t offset;
        size_t size;
    };
    std::vector<Column> columns;
    size_t stride = 0;
    size_t normals = 0;
    bool generate = false;

    Layout(const draco::PointCloud &pc, bool generate_normals) {
        for (int i = 0; i < pc.num_attributes(); i++) {
            const auto *attribute = pc.attribute(i);
            const size_t item = std::max(0, draco::DataTypeLength(attribute->data_type()));
            columns.push_back({attribute, 0, item * attribute->num_components()});
        }
        std::stable_sort(columns.begin(), columns.end(), [](const Column &a, const Column &b) { return Order(a) < Order(b); });
        const bool positions = !columns.empty() && columns[0].attribute->attribute_type() == draco::GeometryAttribute::POSITION;
        generate = generate_normals && positions && columns[0].attribute->num_components() == 3 &&
                   pc.GetNamedAttribute(draco::GeometryAttribute::NORMAL) == nullptr;
        for (auto &column : columns) {
            column.offset = stride;
            stride += (column.size + 3) & ~size_t(3);
            if (generate && normals == 0) {
                normals = stride;
                stride += 3 * sizeof(float);
            }
        }
    }

    static int Order(const Column &column) {
        constexpr int kOrder[] = {0, 1, 3, 7, 6, 2, 8, 4, 5};
        const int type = column.attribute->attribute_type();
        return type >= 0 && type < 9 ? kOrder[type] : 8;
    }
};

void AddNormals(const draco::Mesh &mesh, const Layout &layout, char *vertices) {
    const auto &positions = *layout.columns[0].attribute;
    const auto length = [](const double *v) { return std::sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]); };
    std::vector<std::array<float, 3>> normals(mesh.num_points(), {0, 0, 0});
    for (draco::FaceIndex f(0); f < mesh.num_faces(); ++f) {
        const auto &face = mesh.face(f);
        std::array<float, 3> p[3] = {};
        for (int i = 0; i < 3; i++) {
            if (face[i].value() >= mesh.num_points()) {
                throw std::runtime_error("A face refers to a missing point");
            }
            positions.ConvertValue<float, 3>(positions.mapped_index(face[i]), p[i].data());
        }
        double a[3], b[3];
        for (int i = 0; i < 3; i++) {
            a[i] = double(p[1][i]) - p[0][i];
            b[i] = double(p[2][i]) - p[0][i];
        }
        const double n[] = {a[1] * b[2] - b[1] * a[2], a[2] * b[0] - b[2] * a[0], a[0] * b[1] - b[0] * a[1]};
        const double l = length(n);
        for (int v = 0; l > 0 && v < 3; v++) {
            auto &normal = normals[face[v].value()];
            for (int i = 0; i < 3; i++) {
                normal[i] = static_cast<float>(normal[i] + n[i] * (1 / l));
            }
        }
    }
    for (size_t v = 0; v < normals.size(); v++) {
        const double n[] = {normals[v][0], normals[v][1], normals[v][2]};
        const double l = length(n);
        for (int i = 0; l > 0 && i < 3; i++) {
            normals[v][i] = static_cast<float>(n[i] * (1 / l));
        }
        std::memcpy(vertices + v * layout.stride + layout.normals, normals[v].data(), sizeof(normals[v]));
    }
}

void AddVertices(const draco::PointCloud &pc, const Layout &layout, CanvasDracoGeometry &out) {
    const size_t count = pc.num_points();
    const size_t size = count * layout.stride;
    if (size > INT32_MAX) {
        throw std::runtime_error("The mesh is too large");
    }
    char *vertices = static_cast<char *>(Allocate(size));
    const auto stride = static_cast<int32_t>(layout.stride);
    out.buffers.push_back({vertices, size, static_cast<uint32_t>(count), stride, stride});
    std::memset(vertices, 0, size);
    for (const auto &column : layout.columns) {
        for (draco::PointIndex i(0); i < pc.num_points(); ++i) {
            const auto value = column.attribute->mapped_index(i);
            if (value.value() < column.attribute->size()) {
                std::memcpy(vertices + i.value() * layout.stride + column.offset, column.attribute->GetAddress(value), column.size);
            }
        }
    }
}

// Row: unique id (-1: generated normals), type, DataType, components, normalized, offset.
void AddLayout(const Layout &layout, CanvasDracoGeometry &out) {
    std::vector<std::array<int32_t, 6>> rows;
    for (const auto &column : layout.columns) {
        const auto &a = *column.attribute;
        rows.push_back({static_cast<int32_t>(a.unique_id()), a.attribute_type(), a.data_type(), a.num_components(), a.normalized(),
                        static_cast<int32_t>(column.offset)});
        if (layout.generate && rows.size() == 1) {
            rows.push_back({-1, draco::GeometryAttribute::NORMAL, draco::DT_FLOAT32, 3, 0, static_cast<int32_t>(layout.normals)});
        }
    }
    const size_t size = rows.size() * sizeof(rows[0]);
    out.buffers.push_back({Allocate(size), size, static_cast<uint32_t>(rows.size()), 6, 6});
    std::copy(rows.begin(), rows.end(), static_cast<std::array<int32_t, 6> *>(out.buffers.back().data));
}

void AddTriangles(const draco::Mesh &mesh, CanvasDracoGeometry &out) {
    const size_t size = size_t(mesh.num_faces()) * 3 * sizeof(uint32_t);
    if (size > INT32_MAX) {
        throw std::runtime_error("The mesh is too large");
    }
    out.buffers.push_back({Allocate(size), size, mesh.num_faces() * 3, 1, 1});
    Decoder::GetTrianglesUInt32Array(mesh, static_cast<int>(size), out.buffers.back().data);
}

void Decode(const std::vector<char> &data, const std::vector<Request> &requests, CanvasDracoGeometry &out) {
    out.buffers.reserve(requests.size() + 1);
    Decoder decoder;
    draco::DecoderBuffer header;
    header.Init(data.data(), data.size());
    const auto type = draco::Decoder::GetEncodedGeometryType(&header);
    draco::Mesh mesh;
    draco::PointCloud points;
    const bool triangles = type.ok() && type.value() == draco::TRIANGULAR_MESH;
    if (!triangles && !(type.ok() && type.value() == draco::POINT_CLOUD)) {
        throw std::runtime_error("Unexpected geometry type.");
    }
    const draco::Status *status = triangles ? decoder.DecodeArrayToMesh(data.data(), data.size(), &mesh)
                                            : decoder.DecodeArrayToPointCloud(data.data(), data.size(), &points);
    if (!status->ok()) {
        throw std::runtime_error("Decoding failed: " + status->error_msg_string());
    }
    if (triangles) {
        AddTriangles(mesh, out);
    } else {
        out.buffers.push_back({});
    }
    const draco::PointCloud &pc = triangles ? mesh : points;
    const bool vertices = std::any_of(requests.begin(), requests.end(), [](const Request &r) { return r.kind == Kind::kVertices; });
    for (const auto &request : requests) {
        if (request.kind == Kind::kVertices || request.kind == Kind::kLayout) {
            const Layout layout(pc, triangles && vertices);
            if (request.kind == Kind::kLayout) {
                AddLayout(layout, out);
                continue;
            }
            AddVertices(pc, layout, out);
            if (layout.generate) {
                AddNormals(mesh, layout, static_cast<char *>(out.buffers.back().data));
            }
        } else {
            AddAttribute(pc, request, out);
        }
    }
}

}  // namespace

extern "C" {

CD_EXPORT void canvas_draco_decode_geometry(const CanvasDracoBytes *data, const int32_t *attributes, uint32_t count,
                                            CanvasDracoDone done, void *user) {
    auto *bytes = static_cast<const char *>(data->data);
    std::vector<char> copy(bytes, bytes + data->size);
    std::vector<Request> requests;
    for (uint32_t i = 0; i < count; i++) {
        requests.push_back({static_cast<Kind>(attributes[i * 3]), attributes[i * 3 + 1], static_cast<draco::DataType>(attributes[i * 3 + 2])});
    }
    Pool::Get().Run(data->size, [copy = std::move(copy), requests = std::move(requests), done, user] {
        auto *geometry = new CanvasDracoGeometry();
        try {
            Decode(copy, requests, *geometry);
        } catch (const std::exception &e) {
            geometry->error = e.what();
        }
        done(user, geometry);
    });
}

CD_EXPORT const char *canvas_draco_geometry_error(const CanvasDracoGeometry *geometry) {
    return geometry->error.empty() ? nullptr : geometry->error.c_str();
}

CD_EXPORT CanvasDracoBuffer canvas_draco_geometry_take(CanvasDracoGeometry *geometry, uint32_t index) {
    if (index >= geometry->buffers.size()) {
        return {};
    }
    CanvasDracoBuffer buffer = geometry->buffers[index];
    geometry->buffers[index].data = nullptr;
    return buffer;
}

CD_EXPORT void canvas_draco_geometry_free(CanvasDracoGeometry *geometry) { delete geometry; }

CD_EXPORT void canvas_draco_buffer_free(void *data) { std::free(data); }

}  // extern "C"
