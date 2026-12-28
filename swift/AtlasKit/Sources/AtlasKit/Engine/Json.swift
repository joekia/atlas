import Foundation

/// Any JSON, for the parts of an answer that are only passed on.
public enum Json: Codable, Hashable, Sendable {
    case none, yes(Bool), number(Double), text(String), list([Json]), object([String: Json])

    public init(from decoder: any Decoder) throws {
        let one = try decoder.singleValueContainer()
        if one.decodeNil() { self = .none }
        else if let yes = try? one.decode(Bool.self) { self = .yes(yes) }
        else if let number = try? one.decode(Double.self) { self = .number(number) }
        else if let text = try? one.decode(String.self) { self = .text(text) }
        else if let list = try? one.decode([Json].self) { self = .list(list) }
        else { self = .object(try one.decode([String: Json].self)) }
    }

    public func encode(to encoder: any Encoder) throws {
        var one = encoder.singleValueContainer()
        switch self {
        case .none: try one.encodeNil()
        case .yes(let yes): try one.encode(yes)
        // The engine drops a whole number that is written as 3.0.
        case .number(let number): if let whole = Int64(exactly: number) { try one.encode(whole) } else { try one.encode(number) }
        case .text(let text): try one.encode(text)
        case .list(let list): try one.encode(list)
        case .object(let object): try one.encode(object)
        }
    }
}

extension Json: ExpressibleByStringLiteral, ExpressibleByBooleanLiteral, ExpressibleByIntegerLiteral, ExpressibleByFloatLiteral, ExpressibleByNilLiteral, ExpressibleByArrayLiteral, ExpressibleByDictionaryLiteral {
    public init(stringLiteral value: String) { self = .text(value) }
    public init(booleanLiteral value: Bool) { self = .yes(value) }
    public init(integerLiteral value: Int) { self = .number(Double(value)) }
    public init(floatLiteral value: Double) { self = .number(value) }
    public init(nilLiteral: ()) { self = .none }
    public init(arrayLiteral elements: Json...) { self = .list(elements) }
    public init(dictionaryLiteral elements: (String, Json)...) { self = .object(Dictionary(elements) { $1 }) }
}
